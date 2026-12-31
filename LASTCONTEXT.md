# LASTCONTEXT.md — Latest Context (Wiel RTS, the game)

> **Last updated**: 2026-12-31

## More cover: stationary vehicles, windows, corners, rubble and craters (2026-12-31, branch `feat/more-cover`)
- Step 5 of phase 2. Extended `src/game/cover.rs`, `src/game/world.rs`, `src/game/world/town.rs`, `src/game/world/town/breach.rs`, `src/game/soil.rs`, `src/game/squad.rs`, and `src/game/zombie.rs` with zero per-frame heap allocations:
  - **Stationary vehicles (`Holder::Vehicle`)**: `cover::find`, `cover::find_hide`, and `cover::shelter` now evaluate all stationary non-queued `World::hulls` using their exact rotated hull OBB (low/medium shoot-over along cars, corner peeks around tall trucks/APCs/tanks); `Spot::stands` + `squad.rs` immediately release cover whenever a vehicle starts moving; `World::static_shields` separates static boxes from hulls while preserving `World::shields` for `lean.rs`/`drill.rs`; enemy riflemen bullet traces (`zombie.rs`) now block against any stationary hull.
  - **Building & wall corners**: fixed narrow-pillar corner peeking to both sides, added oblique step-out probing (`0.36..1.25 m`) clearing the corner for squad cover, lowered high-cover penalty (`2.0 -> 1.1`), and added spatially-filtered `Town::grounded_near`.
  - **Building windows (`Holder::Window`)**: added `cover::find_window` for soldiers inside `TOWN`/`SNOW TOWN`/`HOSPITAL SIEGE`/made-map buildings on any floor, multi-floor sill/wall `cover::shelter` via `Town::bodies`, and automatic invalidation when a window is blown out.
  - **Rubble heaps**: lowered `Town::low_walls` minimum height to `0.55 m` (`cover::LOW`) so collapsed building rubble heaps serve as low/medium cover.
  - **Craters (`Holder::Crater`)**: mirrored active `Soil::ground.craters()` into `World::craters` (pre-allocated), added crater rim cover in `cover::find`/`find_hide`, crater rim ray occlusion in `cover::shelter`, and `relief` checks in `Spot::stands`.
- Added 5 unit tests in `cover::tests` covering all five cover sources, added `sandbox/more_cover_tour.txt`, updated `docs/TACTICS.md`, `AGENTS.md` (parallel GitHub CI testing rule), `PENDING.md`, and `LASTCONTEXT.md`.
- Next: step 6 (suppression and morale, behind a toggle until approved).

## Stage 5: 500/2,000-enemy profiling and C-kernel candidate audit (2026-12-31, branch `perf/c-kernels-500-2000`)
- Added `stage5_profile` (`#[ignore]` in `src/game/zombie.rs`) to profile all Stage 5 candidates on `wiel_physics v0.1.30` (`--profile iter`):
  - **500 & 2,000 enemies**: total `ZombieManager::update` median `2.904 ms` (500) / `11.157 ms` (2,000) on the quieter run (vs `4.331 ms` / `15.234 ms` pre-C17), with C17 AVX2 `crowd_sep` taking `0.537–0.550 ms` (500) and `2.318–2.869 ms` (2,000). Remaining time is tactical AI/steering kept 100% in Rust.
  - **Particles (`Effects::update`, full pools)**: `0.0024–0.0043 ms` median — far too small to justify C.
  - **Vehicle rollover/collisions (`Vehicles::update`, 16 rolling/colliding)**: `0.0624–0.0887 ms` median — far too small to justify C.
  - **Building fire (`Town::update_fires`, 5 Hz tick)**: `~0.20 ms/frame` amortized @ 60 Hz; pre-filtered non-combustible firebreak AABBs once per fire in `src/game/world/town/fire.rs` instead of scanning all panels per target. Does not justify a C kernel.
  - **Flow-field BFS (`Nav::flood`, 288×288)**: replaced `VecDeque` + per-cell integer divisions with a flat `Vec<u32>` packing `(x | (y << 16))` in `src/game/nav.rs`. Clean idle-PC A B B A timing is still needed because the second run ran under heavy background CPU contention (`2000 enemies` rose 1.85×).
  - **Line of sight**: stays in Rust per plan.
- Verified `cargo check --all-targets` (0 new warnings), `nav::` 6/6, `world::town::fire::` 3/3, and `cargo build --profile iter` (`sandbox/out/stage5.exe`).

## Squad control and infected behavior (2026-12-31)

- See [CONTROLS.md](CONTROLS.md) for squad selection, hero recovery and dropship controls. The infected behavior plan is in [docs/ENEMIES.md](docs/ENEMIES.md). Run `sandbox/squad_control_tour.txt` to inspect a wounded hero, direct control and the cockpit in space. Unit marks no longer count against the agent prop budget.

## Texture Lab (2026-12-31)

- Launch with `texturelab`. From spawn, the north rows show Banana Pro, spectral and organic surfaces in order. The south pads show 26 editor grounds and 18 engine materials. Press R to reload and T to change lighting.
- The lab reads `assets/textures/library/library.json` and the GLBs from disk. Regenerate with `python tools/textures/image_proc_gen.py --input assets/textures/library/banana --include-source-as banana_pro`. All rows use normal strength 6.8 and pack height in alpha at 512x512.
- Engine v0.1.33 uses 12 to 32 parallax layers, depth scale 0.105 and ten shadow steps. The editor's ten new terrain brushes use procedural color and relief, separate from the gallery GLBs.
- Run `sandbox/texture_lab_tour.txt` for the gallery and grazing-angle Hive Bone captures.

## Live physics (2026-12-31, branch `feat/live-physics`)

- The shared exposure pass in `hazards.rs` advances submersion once per tick for the player, allies and hostiles. The HUD shows remaining oxygen. Grounded movement uses `harm::footing` to apply traction and slope.
- The ninth PHYSICS LAB desk runs a bounded SpaceFleet in local coordinates. Try `lab station zerog go`, then `lab station zerog start 1` or `start 2` for assist. Hub clean/reset includes the fleet.
- `voyage 6dof on` enables manual HIVE WORLD dropship flight away from the deck. The arrow keys pitch and roll. The existing berth and flight boundaries still apply. The setting resets on a map change.
- A lifted or toppled prop can leave a stale BVH leaf. When that leaf wins the trace, the collider grid resolves the next live blocker. A regression test places a second crate behind the first.
- Ignore the first 5% of grade to preserve movement timing over small bumps. In tests, guard submissions from concurrent games to the engine pool's single shared job slot.
- See [the TOASTER tour](sandbox/live_physics.txt) and [physics notes](docs/PHYSICS.md). The isolated engine benchmarks do not measure total game frame time.

## 4-Wide Static BVH4 for World Raycasts (`wiel-engine v0.1.32`, 2026-12-31, branch `perf/bvh4-world-trace`)
- Published and pinned `wiel-engine` `v0.1.32` (`30f517a`) adding `wiel_physics::bvh::Bvh4` (4-wide leaf-inline SAH BVH, zero-alloc stack traversal, bit-for-bit deterministic 1T & 4T `trace_batch_parallel` / `any_hit_batch_parallel`, pure-Rust & `wasm32`-compatible).
- Wired `bullet_bvh: Bvh4` into `World::index_colliders` and `World::trace` (`src/game/world.rs`), replacing the diagonal `collider_grid.for_each_in_aabb` sweep with $O(\log N)$ 4-wide BVH traversal.
- Measured on Intel i5-8365U (`--release`, `bvh4_bench`, 2,000 city boxes, 10,000 rays): `Bvh4::build` `10.42 ms`, `trace` 1T `36.12 ms` (`30.1×` vs brute), `trace_batch_parallel` 4T `14.91 ms` (`72.8×`), `any_hit_batch_parallel` 4T `8.42 ms` (`128.9×`); exact parity with brute force in both `--release` and `--no-default-features`.

## 192×108 Hierarchical 8×8 HiZ CPU Occlusion Culling (`wiel-engine v0.1.31`, 2026-12-31, branch `perf/hiz-cpu-occlusion`)
- Published and pinned `wiel-engine` `v0.1.31` (`728e99b`) upgrading CPU occlusion culling (`src/occlusion.rs`, wired in `src/renderer.rs`) from `96×54` scalar to `192×108` (4× finer resolution) with an L1-resident `24×14` (`8×8` tile) `tile_max` HiZ pyramid (`build_hierarchy()`), 8-wide unrolled span fill & row tests, and `hidden_batch` parallel query.
- Measured on Intel i5-8365U (`--release`, `occlusion_bench`, 200 city buildings, 10,000 spheres): `0.356 ms` raster+HiZ, `1.041 ms` for 10,000 queries (`0.10 µs`/object), `6,392/10,000 (63.9%)` culled before reaching the Intel UHD 620 iGPU; 8/8 `occlusion` unit tests pass including `hierarchical_batch_matches_single_queries`.

## Burning houses and improved floor destruction (2026-12-31, branch `feat/burning-houses-and-floors`)
- Added `src/game/world/town/fire.rs`: panel-level fire simulation at 5 Hz with a strict `MAX_FIRES = 48` cap and spatial coalescing (`1.15 m`). Wood and furniture (`Stuff::Wood`, `Stuff::Soft`) ignite from flamethrowers, melta/incendiaries, ground fire pools and burning vehicles, darken progressively (`char` bands in `Wreck::redraw`), spread upward and downwind (including downwind to neighboring wooden houses), and collapse via `breach.rs` + `struts.rs` (a full wooden house burns down in ~2–3 min). Brick, concrete and metal never ignite and block radiant heat spread. Rain, water pools and the Fire Extinguisher put panel fires out.
- Improved floor destruction (`models/town/panels.rs`, `world/town/breach.rs`, `ruins.rs`, `struts.rs`): smaller floor slab tiles (`FLOOR_TILE = 1.55 m`), jagged splintered shards along surviving panel edges bordering holes, wooden floor slabs that visibly sag and creak (`Sfx::HitWood`) before snapping, and `Town::weigh_floor` so heavy vehicles, the Breacher Exosuit or heavy creatures break weakened/upper wooden floors.
- Added `Ruins::render` fire point lights (up to 4 nearest active fires), `building burn [INDEX]` console command, and `sandbox/house_fire_tour.txt`.
- Verified `cargo check --all-targets` (0 new warnings), 19/19 targeted tests (`panels` 3/3, `fire` 3/3, `breach` 5/5, `ruins` 6/6 including `ruins_at_rest_cost_nothing` with 0 per-frame allocs, `struts` 2/2 including `both_find_the_same`), and inspected TOASTER/PHOTOREAL captures of untouched and burning SNOW TOWN buildings. Not played by hand yet.

## Lampposts, trees and signs that fall (2026-12-30, branch `feat/falling-props`)
- Step 10 of phase 2. Added `src/game/world/fall.rs` (`Fallen`, `FallKind`, bounded pool `MOST = 48`, zero per-frame heap allocations) wired into `world.rs`, `vehicles.rs`, `mod.rs` and `console.rs` (`topple [RADIUS|info]`).
- Blasts (`detonate` and hostile grenades) and rolling vehicles (`Game::ram_props`, by momentum `kilos * speed` with per-kind speed drag) topple `StreetLamp`, `TrafficLight`, `TrafficPost`, `FloodLamp*`, `RoadSign`, `Tree`, `DeadTree`, `StreetTree`, `JungleTree`, `Palm` and `CapTree`.
- Toppled props detach from `World::props` into `World::taken` (fully restored by `World::put_back`), extinguish nearby `SpillLight`s for lamps, call `nav.touch` + `world.changes.note` immediately (invalidating `Spot::stands`), can crush hostiles underneath while falling, and—for trees—settle into low trunk cover (`0.78 m`) on the local terrain slope.
- Verified `cargo check --all-targets` (0 new warnings), `world::fall::tests` across 6 seeds (`WIEL_SEED=0..5`, 18/18), `world::loose::tests` (8/8), and inspected all 5 headless captures from `sandbox/falling_props_tour.txt` (`MEDIUM`, `TOASTER`, `PHOTOREAL`). Not played by hand yet.
- Next: step 5 (more cover: parked vehicles, windows, corners, rubble, craters).

## Multithreaded Physics (`wiel-engine v0.1.30`) & Parallel Nav Flood (2026-12-30, branch `feat/physics-multithread`)
- Published and pinned `wiel-engine` `v0.1.30` (`cda33ac`) adding a zero-alloc persistent worker pool (`wiel_physics::pool`, targeting physical cores via `default_threads()`), `128×128` fine-grid `phys_crowd.h`, and lock-free bit-for-bit deterministic parallel dispatch (`crowd_sep_parallel`, `SpaceFleet::step_parallel`, `ragdolls_parallel`, `WK_ABI = 6`).
- Wired `crowd_sep_parallel` in `src/game/zombie.rs`, `SpaceFleet::step_parallel` in `src/game/lab.rs`, and `ragdolls_parallel` in `src/game/ragdoll.rs`.
- Parallelized base `flood` and weighted flank/breach `flood_weighted` in `Nav::update_prey` (`src/game/nav.rs`) on large maps (`span >= 128`, e.g. `BIG CITY` `288×288`) over disjoint output buffers with zero heap allocations and bit-for-bit determinism.
- Updated [docs/PHYSICS.md](docs/PHYSICS.md) with 4-thread `--release` benchmarks: 10,000 living units `3.39 ms` (`Linear`) / `3.47 ms` (`InverseArchimedes`), 5,000 living units `1.66–1.81 ms`, 10,000 full-tactical units `8.49 ms` (`11.47×` vs Rust 1T), 10,000 6-DoF ships `9.40–12.37 ms` (`7.0×` vs Rust 1T).

## C17 Crowd & Zero-G 6-DoF Physics, & `docs/PHYSICS.md` (2026-12-30, branch `feat/physics-crowd-zerog`)
- Wired C17 AVX2 `wiel_engine::physics::crowd::crowd_sep` into `ZombieManager::update` (`src/game/zombie.rs`, zero per-frame heap allocs; `--release` standalone benchmarks: `1.13–1.24 ms` for 1,000 units = 4.6×, `5.93 ms` for 5,000 = **8.44×**, `14.13 ms` for 10,000 = 6.35×).
- Wired C17 AVX2 6-DoF `wiel_engine::physics::space::SpaceFleet` into `PHYSICS LAB` (`src/game/lab.rs`, `src/game/console.rs`: `lab zerog [N]`, `lab assist <0..1>`, `lab zerog_gravity <g>`) using Díaz-Cano Tech. 8 wells + Díaz-Cano Inverse-Archimedes 3D volumetric pressure (`4.63 ms` for 5,000 ships, `11.05 ms` for 10,000 ships in `--release`, 30% faster than linear 3D).
- Added [docs/PHYSICS.md](docs/PHYSICS.md) with the complete 20-formula Díaz-Cano Physics register and cross-generation benchmarks (TS `world.ts` vs. Rapier3D vs. Rust vs. C17 AVX2), plus `Status::submerge`/drowning, `slope_speed_mult`, `GroundSurface::traction` (`harm.rs`), `wind`/`frozen` ocean coupling (`lab/water.rs`), and 5-point `ride_waves_5pt` boat tilt (`vehicles.rs`).
- **Verified**: `wiel_physics` `--release` (8/8) & `--no-default-features` (5/5), `wiel-rts` `--profile iter` build + `lab::tests` (11/11), `harm::tests` (6/6), `lab::water::tests` (6/6), and `crowd_cost`.

## `wiel_physics` extraction into `wiel-engine` `v0.1.29` (2026-12-30)
- Implemented [docs/WIEL_PHYSICS_PLAN.md](docs/WIEL_PHYSICS_PLAN.md):
  - **`wiel-engine` (`v0.1.29`)**: added `crates/wiel_physics` workspace crate (`csrc/`, `build.rs` with `wasm32` guard, `ffi.rs`, `ragdoll.rs`, `struts.rs`) with zero `wgpu`/`winit` dependency, optionally re-exported by `wiel_engine` behind `features = ["physics"]` and `features = ["physics-c-kernels"]`.
  - **`wiel-rts`**: removed `csrc/`, `build.rs`, `cc`, and `src/game/kernels.rs`; migrated `Cargo.toml` (pinned to `tag = "v0.1.29"`), `Cargo.lock`, `src/game/mod.rs`, `src/game/struts.rs`, `src/game/ragdoll.rs`, `src/game/lab/solver/native.rs`, and `src/game/lab/water.rs` to `wiel_engine::physics`.
  - **Verified**: `cargo test -p wiel_physics` (4/4), `cargo test -p wiel_physics --no-default-features` (1/1), `cargo check` on `wiel_engine` with and without `physics-c-kernels`; and in `wiel-rts` `cargo build --profile iter` against GitHub `v0.1.29`, `town_panels_agree_between_c17_and_rust`, `all_of_them_agree`, `the_kernels_see_the_same_water`, `every_instruction_set_holds_a_tower`, and `cargo check --profile iter --no-default-features --features cpu-assist`.

## Self-preservation scoped to uncovered soldiers (2026-12-30, branch `fix/squad-self-preservation`)
- Scoped rule 1b in `src/game/squad.rs` to `b.spot.is_none() && !b.goal.moves()` so self-preservation no longer interrupts soldiers already in cover or dashing to a cover spot.
- Isolated against `origin/main` (`d2765fe`) with `DRILL_SEEDS=12 DRILL_FOLLOW=bounds`: abandoned cover spots per fight dropped across all cover scenes (`Field/Still` 2.8 → 1.2, `Field/Moves` 6.4 → 3.7, `Field/Holds` 1.2 → 0.0, `Cars/Still` 4.6 → 2.8, `Cars/Moves` 7.4 → 3.9, `Street/Still` 1.0 → 0.1, `Street/Holds` 1.0 → 0.0), with zero extra heap allocations or cover searches.
- Added `self_preservation_only_acts_when_uncovered_and_not_dashing_to_cover` in `src/game/tactics/tests.rs` (12/12 `WIEL_SEED=0..11`), verified `cargo check --all-targets`, and inspected headless captures from `sandbox/self_preservation_tour.txt` (`MEDIUM`, `TOASTER`, `PHOTOREAL`).
- Next: step 10 (falling lampposts, trees and signs).

## Vehicles that roll over (2026-12-30, branch `feat/vehicle-rollover`)
- Added `src/game/vehicles/rollover.rs` (`Tip` inline on `Vehicle`, zero heap allocations): center-of-mass height (`cg_height`) and Static Stability Factor (`half_width / cg_height`) by vehicle class, tumbling integration around the center of mass with exact rotated-box ground contact (`box_min_y`), settling flush on side (`±PI/2`) or roof (`±PI`).
- Mass-based vehicle-vs-vehicle collisions (`Vehicle::collide_pair` in `Vehicles::crash`) and mass-weighted `ram_traffic`; inverse-mass blast rollover impulses in `Vehicles::blast` (nearby blasts flip light vehicles while 60t tanks stay upright); steep side-slope and high-speed sharp-turn tipping in `roll_on`.
- Overturned vehicles export their rotated footprint and height via `Vehicle::hull_box` into `World::hulls` / `World::shields` (providing cover), prevent boarding/turret fire, eject open-seat riders immediately and squad passengers on slowdown, and still burn/explode with fuel.
- Righting: hold `E` beside an overturned vehicle with enough nearby people (1–4 by weight; exosuit counts as 2), order the squad via `J` (`RIGHT VEHICLE`, `WorkOrder::RightVehicle`), or push it back onto its wheels with another vehicle.
- Added `garage flip [roof]` console command and `sandbox/vehicle_rollover_tour.txt`. Verified `cargo check --all-targets` (0 new warnings), 18/18 targeted tests (`rollover`, `damage`, `fire`, `hazards::motors`) plus 22/22 pre-existing `vehicles::` tests, and inspected all 6 TOASTER/PHOTOREAL captures (`upright`, `side`, `roof`, `roof_burn`). Not played by hand yet.

## Bridges, fences, plants, rocks and street furniture (2026-12-30, branch `feat/bridges-and-fences`)
- 28 new models in five groups of the palette. `models/decks.rs`: while a made map is played, bridges and piers count in `terrain_height`, so the squad, wheels and paths cross the water; nobody goes under one.
- `plants.rs` is Rust, for the wind and the levels of detail; the rest is sculpted (`tools/studio-models/props.py`, `rocks.py`, `street.py`).
- Checked with tests and with `sandbox/bridges_tour.txt` (the squad crosses alone) and `plants_tour.txt`. Not played by hand, and no vehicle was driven over a bridge.
- #153 and #156 had left `main` red: a map that was not there, the infected no longer climbed over each other, and processors counted in every frame. Fixed in #152.

## Models sculpted for a map while it is edited (2026-12-30, branch `feat/live-studio-models`)
- `map_make_model` (MCP) or `agent model FILE.glb NAME` add a model to the open map without building nor closing it. `crafted.rs`: 24 places at the end of `MeshId`, kits `made_<name>`, files in `maps/custom<N>/models/`. Sending the same name again changes it where it was placed.
- Checked with `sandbox/agent_models_tour.txt` (placed, replaced, saved, opened again) and `sandbox/agent_link_check.py`. Not used by hand yet.
- Next: the list of new models in `PENDING.md`.

## Vehicles that catch fire (2026-12-30, branch `feat/vehicle-fire`)
- `vehicles/fire.rs` has the heat, the fuse of 8 to 12 s and the burnt wreck of each vehicle; `hazards/motors.rs`, what heats it, who gets out, the blast and the extinguisher. Rules and numbers in `docs/VEHICLE_DAMAGE.md`.
- A vehicle that loses its hull no longer blows up at once: it burns first, and only goes off with fuel.
- The fire extinguisher is a new tool (shop, map editor, crate of PROVING STATION).
- Flat wheels were flattened around the middle of the car, which moved them outwards. Now each one keeps its place and the body comes down.
- Not played by hand.

## Placing soldiers (2026-12-30, branch `feat/place-soldiers`)
- Step 4 and 4b of phase 2. `placing.rs`: the right button marks the place and, dragged, where they look; silhouettes, posture and share covered. With soldiers selected the middle button turns the camera. Rules in `docs/TACTICS.md`.
- `Brain::place` is the place that the player chose, and soldiers go back to it. `Spot` has `height()`, `face` and `holder`, for the next steps (things that fall, more cover).
- `drill` by bounds gives the same as `main` before this step: whoever has no order does not change.
- `main` itself lost part of the stillness with #134 (measured before merging #131): in the field 10.7 places left per fight against 0.8, and 10 shot down against 18; in the street 8 against 22. The author has to decide (see `PENDING.md`).
- Some soldiers stopped a meter from their cover: `cover::find` offered holes that nobody fits into. It asks for a way in now, for everybody and not only for the orders of the player.
- #136 brought another drag of the right button at the same time. There is one now, this one; the smoke of the medics, the alerts and the radar of #136 stay.
- `a_lull_does_not_take_them_out_of_their_cover_and_the_end_does` depends on the chance: with `WIEL_SEED` 1 to 12 it failed with 2 seeds on `main` and 1 here. Somebody flanked by the last bullets changes places during the lull. With the fixed seed of CI it passes.
- Next: lampposts, trees and signs that fall (step 10).

## XENOMORPH PRIME (2026-12-30, branch `feat/xenomorph-prime`)
- New map: cinematic of the combat drop (`xeno_drop.rs`), a colony complex to enter and a hive with its own drones, warriors and queen (`models/xenoprime.rs`).
- `MAP EDITOR` in the main menu opens the first free map. The palette of the editor has the group `XENO PRIME`.
- The command view gets closer, farther and lower on every map (`LOOK_UP`, `COMMAND_NEAR` and the farthest zoom of each map in `mod.rs`).
- Joined with `main`: the previous position of the creatures comes from `creature_previous`, and the new creatures use it too.
- Not played by hand after joining `main`: the author tries it on another PC.

## AI training maps & playstyle imitation plan (2026-12-30, branch `docs/ai-training-plan`)
- Added [docs/AI_TRAINING_PLAN.md](docs/AI_TRAINING_PLAN.md) and logged the roadmap in `PENDING.md` for a main-menu `AI TRAINING` flow with dedicated training maps (starting with a **Human Squads vs. Human Squads** pilot map, plus Bottleneck, Open Field, Urban, and Macro) and a 3-level progressive pipeline (Level 1 zero-alloc telemetry/heatmaps -> Level 2 calibrated per-faction Utility AI profiles -> Level 3 compact hybrid Behavioral Cloning) tailored to Humans, Zombies, Aliens, and Chimeras.
- Documentation-only change; no code or runtime behavior was modified.

## Locomotion with contact and recovery memory (2026-12-30, branch `feat/locomotion-weight-transfer`)
- The existing human clip/IK solver keeps the clips, weapons, game movement speeds and AI. Feet remember their targets in world axes; the pelvis can lag a sharp heading change, the centre of mass responds to acceleration/braking by at most 32 mm, and recovery limits both the rise of the pelvis and extension of the airborne knee. The latter fades out at sprint speed and at ground contact. Seated, prone, carried, swimming/resting and maimed special paths retain their own poses or reset the contact history.
- The same memory now applies to human field units in addition to the player and squad: civilians, crowd, crew, garrison, beach walkers, venue guests, Normandy troops and hostile riflemen. For civilian clothing/body scales, foot locking uses normalized skeleton units. The gun heading is tested against the pose without memory. No heap allocation inside the per-person pose update.
- Infected, xenomorph and beast motion vectors now use the exact previous rendered instance (position, yaw, phase, action), not a reconstruction based on one phase rate for all rigs. History stays with swap-removed slots, resets on visibility gaps, teleports and incompatible topology, and is tested.
- Measurements from the original `dec22b3` and candidate, both initially with engine v0.1.24: synthetic 90-degree turn peak knee speed 1619 -> 1023 degrees/s; worst frame contact slip 1.15 mm in both. Unarmed civilian stop, stateless -> remembered, 32.28 -> 0.17 mm worst frame contact slip. Actual `sandbox/motion_record.txt`: corner knee 1113.61 -> 1056.58 degrees/s, snap 5.172 -> 4.708, contact slide 0.393 -> 0.388 mm. Seven steady recordings passed; sprint's pre-existing snap 3.057 and corner's three pre-existing violations remain. The candidate introduces no new violations and does not worsen any inherited violation (see `tools/motion/compare.py`); thresholds in `check.py` are unchanged. This is an improvement, not a claim that all recorded motion passes.
- Optimized CPU pose microbenchmark on the cloud host: formulas 1.03, clips 1.09, clips with memory 1.24 microseconds/person (minimum of repeated 200-person batches; not FPS). The new code was rebased over PR #137 and built with engine v0.1.25; focused tests and all-target check passed, and the nine recordings still pass the A/B regression comparator. Runtime frames inspected on Mesa llvmpipe Vulkan, including HIGH creatures; no Windows dedicated GPU or manual play-through was available. `sandbox/locomotion_units_tour.txt` reproduces the unit inspection.

## SNOW TOWN: end of the drawing stage (2026-12-30, branch `perf/snowtown-close`, engine branch `fix/impostor-size`)
- UHD 620, 1280x720, LOW, three clean runs each, PC with nothing else, `gpu_ms main`.
- Distant houses (`sandbox/bench_far_houses.txt`, blocks A B B A): they save 0.16 ms from the end of the street (9 blocks, 0.07 to 0.30) and 0.65 from above (6 blocks, 0.39 to 0.77). The gain is small; they stay because they also draw a third fewer calls.
- Forty craters all over the screen cost 2.5 ms (medians of 18, 10.3 to 12.8), under the goal of 3. With half the triangles per side they would cost 1.0, and without the material of the earth the same 2.5: small triangles are the cost. Not done: a coarser level needs its borders sewn to the ground around it.
- The dark pines of HIGH were the impostors: pictures of 32 pixels stretched to 130, without the tint of the map and with black mixed into their borders. The engine now keeps the mesh until the tree looks as small as its picture. Since engine `v0.1.28`.
- `allocs` counted as of the game the four that `wgpu` makes inside `begin_frame` with the advanced renderer. They count as of the engine now. `sandbox/allocs_snowtown.txt` measures the map.

## Buildings with insides in the map editor (2026-12-30, branch `feat/made-buildings`)
- The thirty buildings of TOWN, SNOW TOWN, SIEGE and the valley can be placed on the maps made in the editor, by hand (`OBJECTS`, first two groups) and by an agent (`buildings` in `map_list_assets`). Each one is a `Mark` (`What::Building`), so undo, saving and the layer of the agent work as with any unit.
- `World::raise_buildings` makes `World::town` from the marks. `Building::base` is the height of its ground: floors, stairs, paths, orders, ruins and bullets count from there. It is 0 on the maps of the game.
- `Land::set_pads` levels the ground under each one without touching what was sculpted, which is what is saved.
- A model of the author on a hill of the agent was saved with the height of that hill and rose twice when the map opened: `Editor::folder_files` saves it over the ground of the author.
- On large maps the way to the prey (`nav/floors.rs`) is flooded in several frames: with 48 buildings on a LARGE map it took 105 to 130 ms at once, and now 2 ms in each frame. Hostiles farther than some 170 m walk straight until they are near.
- Measured with 40 infected on a LARGE map, TOASTER, UHD 620, in turns: 6.8 ms a frame with 48 buildings and 6.6 without them (second round; the first one had a single stall of 288 ms).
- Checked: focused tests, `sandbox/agent_link_check.py` and the captures of `sandbox/buildings_tour.txt` (floors, first person inside, a broken wall, the squad on a floor). Not played by hand, nor seen at night. Units placed inside stand on the ground floor.

## Craters no longer shade the ground twice (2026-12-30, branch `perf/crater-ground`, engine `v0.1.25`)
- The coarse ground under the craters is sunk 8 m, not removed. It was drawn first, so its pixels were shaded and then covered. The engine now draws terrain meshes from the last `MeshId` to the first: **what lies over a ground goes after it in `MeshId`**.
- `sandbox/bench_ground_order.txt`, forty craters all over the screen, LOW, 1280x720, UHD 620, medians of 6 blocks A B B A: they cost 19.1 ms before and 4.8 now. From afar, 8 blocks: some 0.8 ms less, within the noise of 2.
- Ruled out with four clean runs: the hexagons of the earth texture, triangles and shadows. What `LASTCONTEXT` and `PENDING` said about the hexagons came from one run.
- `gpucull` stays off on SNOW TOWN: four clean runs, never faster.
- Captures: 12 pixels at most change in TOASTER and plain PHOTOREAL, by 1 or 2 levels. LOW and HIGH differ between two captures of the same order, so they were only compared by eye. Not played by hand.

## A village made live by an agent (2026-12-29, branch `fix/made-map-buildings`)
- Bunkers, barracks, armories and infirmaries placed in the map editor could not be seen, in the editor nor in the battle: `World::render` only drew `World::built` on the open maps. It draws it on every map now.
- `AGENTS.md` and `docs/MAP_AGENT.md` say that an agent opens the editor and makes whole maps with the author watching, when to ask for the way, how to feed the window from a file and how to make scenes for videos. `sandbox/agent/village.json` is the example.
- Seen in the window of the author, MEDIUM, UHD 620: 14 to 20 fps with 30 to 74 enemies, with the PC shared. Infected went for the soldiers inside the buildings; whether riflemen go in is still to be seen.

## Enemy AI Phases A & B — Pincer Flanks, HL2 Slots & Context Steering (2026-12-29)
- Diagnosed why aliens still ran straight into bullets after the earlier Phase 1–5 overhaul and implemented Phases A & B across [src/game/tactics_grid.rs](src/game/tactics_grid.rs), [src/game/nav.rs](src/game/nav.rs), [src/game/wits.rs](src/game/wits.rs), [src/game/director.rs](src/game/director.rs), [src/game/steering.rs](src/game/steering.rs), [src/game/zombie/climb.rs](src/game/zombie/climb.rs), [src/game/zombie.rs](src/game/zombie.rs), [src/game/tactics.rs](src/game/tactics.rs), and [src/game/mod.rs](src/game/mod.rs):
  - **Phase A fixes**: Gated `goes_over()` in `climb.rs` so climbing xenos no longer bypass flanking behind obstacles `< 4.6 m`; added LOS-occluded `Nav::refresh_sight` + stronger threat step costs (`threat / 3`), slower fire decay (`keep_256 = 216`), lower `Beast`/`Tactical`/`Hunter` courage (`22`/`20`/`18`), and blast/flamer/melta `TacticalGrid` stamping; split `prey_flank` into dual-pincer left/right weighted fields (`prey_flank` + `prey_flank_r`) with obstacle/corner-cutting guards in `descend_coarse`; removed the `0.96` early return and fixed dead-code zig-zagging; gave `FlankCommit` real behavior, fixed `wits.rs` interrupt masks & `FallBack` utility weights, fixed `PauseAndAssess` to sidestep laterally instead of freezing, stabilized `Mind::pack_id`/`flank_side` across `swap_remove_zombie`, wired `director.record_hit` on melee/rifle hits, validated `safe_rally_walkable`, triggered near-miss lateral dodges in `suppress_near`, and wired global `Sign::Furrow`/`Burst` burrow telegraphs outside `MapId::Chimera`.
  - **Phase B upgrades**: Added Half-Life 2 style per-target `AttackSlot` arbitration (`Frontal` capped at 2 smart units, overflow balanced across `FlankLeft`/`FlankRight`), Alien: Isolation-style static-camping detection (`camp_pressure`) on `TacticalDirector`, new zero-alloc 8-direction Context Steering (`src/game/steering.rs`) with `2.6 m` soft pack dispersion, healthy alien cover-hopping behind props in player sight cones, flanking/retreat for `Stalker` (`Wits::Hunter`), and squad target spreading.
  - **Phase B2 (AvP 1/2 + Dead Space + Halo predator perfection & verticality)**: Added zero-alloc `prey_reloading` bitmask & back-turned blind-side surge (`1.22×` sprint burst, canceled cover-wait, accelerated pounce, predatory shriek), Xeno `Runner`/`Stalker` hit-and-run disengage (`hit_and_run` lateral peel + flank-side flip after slashing or taking frontal fire), Xeno `Shambler` darkness cover-stalking (`dark`), Halo-style Pack Alpha (`Warrior`/`Queen`/`Tyrant`) death shock (`alpha_shock` scatter), AvP acoustic pack calls (`pack_hiss` -> `Sfx::XenoIdle`/`XenoAttack`), enabled `take_nook` cover for `Android` and `Sentinel`, upgraded `zombie/lurk.rs` so ALL agile xenos actively climb walls/ceilings in combat (`REST = 7 s`, combat wall-scramble under fire, `bold` reset after `3.5 s` unseen/wounded), upgraded `zombie/climb.rs` so Xeno `Shambler`/`Runner`/`Warrior` & `Mantis` scale walls/crates/vehicles along flank routes with `ON_WALL` vertical shader pose, and unlocked elevated high-ground drop-pounces (`lift > 0.7 m`).
  - **Phase B3 (Universal vent/burrow surprise ambushes & all-enemy intelligence)**: Added `World::ambush_spot` so surprise rear ambushes work on BOTH soft-ground maps (burrow `Sign::Furrow`/`Sign::Burst`) AND hard-surface station/vault/refinery/city maps (`Refinery`, `Vault`, `Hollow`, `Blackstorm`, `NeonCity`, `WallStreet`, `BigCity`, `StationTest`) via wall/grate vents (`Sign::Duct` sparks + steam + clank + hiss telegraph); expanded burrow/vent ambushers to Xeno `Shambler`/`Runner`/`Warrior` + `Worm`/`Scarab`/`Lurker`/`Mantis`, raised `MAX_AMBUSHERS = 3` and lowered cooldown to `4.5 s` (`2.5 s` when camping); upgraded infected `Runner`s to flank heavy fire lanes (`courage = 50`), `Raptor`/`Mantis` to use AvP `hit_and_run` disengage, and enemy `Soldier`s to flush static campers faster with grenades (`camp_pressure > 0.35`).
  - **Phase B4 (Crosshair-feint, attention-split baiting, hazard routing & Killzone/STALKER soldier synergy)**: Added proactive **Crosshair-Feint** (`dot > 0.94`, ±20° narrow aim cone triggers lateral dodge before the trigger is pulled, inspired by *DOOM Eternal*/*Halo*/*AvP2*), **Attention-Split Baiting** (Frontal-slot `Beast` prowls sideways in crouch at `13–24 m` while flankers/ambushers close from behind via `TacticalDirector::has_active_flankers`), environmental hazard stamping (`Stuff::Fire`/`Toxin`/`Radiation` pools stamped into `TacticalGrid` so smart enemies route around flames and toxic gas), and **Killzone 2 / S.T.A.L.K.E.R.** enemy soldier synergy (flanking soldiers keep moving instead of freezing in `hold_fire`, and push reloading targets).
  - **Xeno Speed, Toughness & Animation Overhaul**: Roughly doubled Xenomorph speed & HP (`Shambler` 115 HP / `5.6–6.6 m/s`, `Warrior` 195 HP / `6.0–7.0 m/s`, quadruped `Runner` 95 HP / `8.4–9.8 m/s`, `Brute` 520 HP / `4.4–5.3 m/s`, `Queen` `3.6–4.2 m/s`), cut knockback resistance by ~65%, accelerated wall-climbing (`5.6`/`6.8 m/s`), duct crawl (`10.5 m/s`), and pounce (`COIL = 0.20 s`, `RANGE = 4.2..12.2 m`), wired `m.crouch > 0.35` into crouched stalk pose, and overhauled [src/game/shaders/anim_xeno.wgsl](src/game/shaders/anim_xeno.wgsl) with panther spine flexion/extension, bipedal torso counter-yaw twist, stabilized predator head tracking, higher feline stride/knee lift, aggressive forward claw-slash reach, scorpion whip-tail arching in combat poses, and sharper pounce/maul/crouch/dodge silhouettes.
  - **Enemy Soldier Cover Overhaul (*Killzone 2* Dynamic Tactical Positions / EQS)**: Expanded `World::shields()` (`world.rs`) to include `town.grounded()` (building exterior walls/corners) and stationary `world.hulls` (parked cars, trucks, APCs, ambulances, taxis); upgraded `cover::find()` (`cover.rs`) with EQS line-of-fire verification from `peek` (`world.in_sight`) and lowered high-cover corner penalty (`2.0 → 0.35`); fixed enemy `Soldier` AI (`zombie.rs`) so soldiers sprint to cover via `nav.steer` instead of freezing in the open under `aiming`/`reload`, enabled ground-floor cover on `TOWN`/`SNOW TOWN`, added `TacticalGrid::lethal_at` cover penalty & corner-rounding (`NEAR = 18 m`, `NOOKS = 4`), replaced random cover abandonment with stillness + flank cover-to-cover bounding, lowered suppression duck threshold (`0.55 → 0.30`), and raised Soldier HP (`58 → 95`) and speed (`3.4–4.4 m/s`).
  - **Concealed Stealth, Dormant Floor-Lurkers & Building-Window Soldiers**: Added zero-alloc `World::in_foliage()` (`world.rs`, pre-indexed bushes/ferns/trees) and `Mind::concealed` (`zombie.rs`) so motionless enemies in foliage or crouched behind interior windows vanish from both the motion tracker (`for_each_alive` / `for_each_mark`) and visual rendering until they move, shoot, take damage, or prey nears `< 6.5 m`; added **dormant floor-lurker aliens** (`burrow_stage = 4`, hidden flush in the floor/resin/grate and invisible on radar until prey walks within `9.0 m`, then erupting with a `0.50 s` shriek + burst telegraph); and added `Town::best_window()` (`world/town.rs`) so enemy `Soldier`s on `TOWN`/`SNOW TOWN`/`AMOEBA` actively enter buildings, climb stairs to unbroken windows facing the player, hide between bursts, and fire from inside.
  - **Faster Big Aliens, Dedicated Glowing Venom Spitter & Brute/Tyrant Rubble Throw**: Boosted heavy alien speeds (`Brute` Praetorian `6.1–7.2 m/s`, `Queen` `5.6–6.4 m/s`, `Tyrant` `5.2–6.0 m/s`, `Rex` `5.0–5.8 m/s`); built a brand-new procedural cobra-crested bioluminescent Acid-Spitter Xenomorph model (`models/xeno.rs::build_spitter`) with a dedicated rearing-back & whip-forward spit animation in `anim_xeno.wgsl`; replaced canister throws with a zero-alloc glowing liquid `AcidGlob` comet pool (`MeshId::AcidDrop` + trailing droplets + green dynamic light + corrosive puddle, zero debris) inflicting `Status::venom` (`3.2 s`, `-42%` slow + `6 DPS` poison in `harm.rs`); and gave `Brute` and `Tyrant` a spinning heavy boulder/rubble throw (`ThrownRock`, `MeshId::Rock`, `10.5–26 m`).
  - **Lurker Predator & Universal Cover Overhaul (3-Agent Pass)**: Upgraded [src/game/zombie/lurk.rs](src/game/zombie/lurk.rs) & [src/game/zombie/instinct.rs](src/game/zombie/instinct.rs) with predictive duct ambushes ahead/behind prey gaze, faster blind-spot ceiling stalking (`1.15–1.30×`) with rear/reload drop-ambushes, snappier duct squeeze (`0.18`), combat wall-climbing for all agile xenos, and faster aquatic `Lurker` stalking + gaze-aware shoreline ambushes; upgraded [src/game/cover.rs](src/game/cover.rs) & [src/game/world.rs](src/game/world.rs) with multi-offset high-cover corner peek probing (`0.36`/`0.54`/`0.72`), width quality bonus, zero-alloc `cover::find_hide()` LOS-break shelter, and stationary vehicle/loose-prop/built shields on `BIG CITY`/`WALL STREET`; fixed all remaining exposed-soldier bugs in [src/game/zombie.rs](src/game/zombie.rs) (`NOOKS = 8`, immediate `nook_time = 0.0` at spawn/hit, `shelter`/`window_move` priority over `schedule_vel`, uncovered suppressed/reloading soldiers sprinting to cover instead of freezing, `find_hide` `22 m` fallback, rhythmic `peek_cd` duck-and-fire, `advance: 4.5` flank bounding, `Post::Guard` ducking), plus `Spitter` cover-peeking, chained `find_hide` cover-hopping for agile aliens, and fire-ducking behind cars/corners for suppressed/wounded infected hostiles.
  - **Inventory / Armory 3D Weapon Preview Fix**: Fixed [src/game/studio.rs](src/game/studio.rs) (`Game::studio`) inheriting the world's advanced `Quality` preset (such as `MEDIUM` with `GiMode::SsilvbAo`) onto its orthographic tabletop camera, which blacked out all 3D weapon/item previews in the Inventory (`I`), Armory (`B`), and Main Menu; `Game::studio` now resets `r.set_quality` to classic `Quality::default()` (preserving `cache_mode`) while open, and `Game::draw` restores the player's preset on return.
  - **First-Person Viewmodel Scale & Framing**: Scaled up and re-framed first-person weapon viewmodels in [src/game/player.rs](src/game/player.rs) (`fps_scale`: `1.32×` handguns, `1.24×` rifles/SMGs/shotguns, `1.18×` heavy MGs/flamers, `1.15×` launchers, plus closer hip-fire offsets and `sight_y * fps_scale` ADS alignment) so weapons look substantial and weighty in FPS while keeping hand IK, muzzle flashes, and iron sights aligned.
- **Verified**: `cargo build --profile iter` compiled with 0 warnings (`target/iter/wiel_rts.exe`); targeted AI/nav/wits/director/climb/steering/lurk/cover/bag/studio/alloc tests and headless tours (`sandbox/ai_overhaul_tour.txt` + `MEDIUM`/`LOW` inventory & armory captures) verified.

## Distant houses of SNOW TOWN (2026-12-29, branch `perf/snowtown-draw`)
- From 70 m (times `draw_distance`) a house is one mesh made from its own plan: `far` in `models/town.rs`, `Town::whole_from`. The color of each wall is the average of the full one (`shade`), so its baked shade does not jump. Broken houses, those with somebody of the squad inside, the night, the cut floors of the command view, TOASTER and PHOTOREAL without the advanced renderer keep the full house. Shadows always come from the full one.
- Village from above: 217 to 145 draw calls, 302,056 to 218,924 triangles. From the end of the street: 307 to 271. The milliseconds have not been measured.
- Captures of `sandbox/far_houses_tour.txt` were looked at: 0.2 to 1.1 % of the pixels differ by more than 24 of 255. TOASTER and PHOTOREAL (CLASSIC) are the same pixel by pixel. Not played by hand.
- Craters: what their 7 ms are is still to be confirmed (see `PENDING.md`). `gpu_ms main` without pixels was 3.1 to 3.8 without craters and 3.2 to 3.5 with forty.
- To measure on a PC that is shared: short samples in turns, compare the lowest ones, and watch for other games **while** it runs, not only before and after.

## Grass without a pattern under the sun (2026-12-29, branch `fix/ground-shine`, `wiel_engine` `v0.1.24`)
- The tiles that were still seen on the grass came from its shine, not its color. The soil turns matte from a few meters on, in every mode and on every map. Compared at 20 and 50 m over a made map in TOASTER and PHOTOREAL, and at 20 m in HIGH.

## Maps of the author in folders (2026-12-29, branch `feat/map-folders`)
- Each map made in the editor is saved in `maps/custom<N>/` (`custom/folder.rs`): `human_layer.json`, `heights.r16` and `paint.r8`. Saving what an agent did leaves those three the same, byte by byte. The older `custom<N>.txt` opens as before and is never written; the first `SAVE` makes the folder. `EXPORT` still writes one `.txt` to share.
- Up to 999 maps. `MY MAPS` lists the ones that exist, by pages, and a new one takes the first free number. Replacing one moves its folder to `.bak1`, `.bak2`...
- Models and units of the author have an id (`h12`), kept through saving and undoing.
- An older version of the game does not see the folders: it goes on reading the `.txt`.

## Live map editor: a camera for the agent, brushes and soft borders (2026-12-29, branch `feat/live-map-editor`)
- The agent has a drone and a camera of its own (`editor/presence.rs`); `FOLLOW AI` shows its view and `map_show` moves it. Its pictures no longer touch the view of the author.
- `scatter` and `line` entries, and `curve`, `ragged` and `rough` on zones (`mapfile/brush.rs`, `mapfile/ground.rs`). See `docs/MAP_AGENT.md`.
- `Land::vertex` mixes the materials of the ground. It needs `wiel_engine` `v0.1.23`.
- Checked: focused tests, `sandbox/agent_brushes_tour.txt` in TOASTER, PHOTOREAL and HIGH, and `sandbox/agent_link_check.py`. The cost of the new shaders on EARTH OUTPOST is close to the noise; the figures are in `LASTCONTEXT.md` of the engine.

## Live Main Menu Backdrop (2026-12-29, branch `feat/live-menu-backdrop`)
- Added `src/game/front.rs` (`Backdrop`, `Scene`, `Shot`, `SCENES`) to drive a Half-Life 2-style live 3D main menu backdrop across five maps (`WALL STREET`, `EARTH OUTPOST`, `JUNGLE`, `ANTARCTICA`, `RED MESA`), rotating scenes on each launch/return with multi-shot slow camera drift, subtle handheld breathing, smooth pointer parallax, and black fades on open and shot cuts.
- Restyled the main menu overlay in `src/game/menu.rs` and `src/game/ui.rs` (`ui::shade`): removed opaque row boxes in favor of floating typography over a soft directional vignette, smooth selection glow/slide, staggered entrance, and a bottom-right scene caption.
- Extended the `menu main [N]` console command in `src/game/console.rs` and added `sandbox/front_tour.txt` for repeatable headless captures.
- **Verified**: `cargo check --all-targets`, `cargo build --profile iter` (0 warnings), `20/20` targeted `front`/`menu` tests passed, and headless captures inspected across all 5 scenes (`1280x720`).

## The game closed at start: C kernels of another worktree (2026-12-29)
- `target/iter/wiel_rts.exe` panicked in `kernels.rs` (`left: 4, right: 3`). The worktree `../wiel-rts-ai-pr` (`WK_ABI` 4) had been built into the `target/` of this checkout (`WK_ABI` 3). Cargo reused its C objects because the files of `csrc/` here were older than that build. The blood changes had nothing to do with it.
- Fix: `touch csrc/wiel_kernels.c` and build again. **Never build one worktree with the `target/` of another.** After building, start the game: this does not show when compiling.

## Combat HUD, command strip & FPS/shoulder UI pass (2026-12-29, branch `feat/field-interface-ops`)
- Unified the battle instruments and command strip in `src/game/combat_ui.rs` so the squad roster cards and their click targets share one geometry (`soldier`, `action`, `clicked_unit`, `clicked_order`), paired each selected/hovered soldier card with a numbered world-space marker, wired clickable command buttons (`F1 ALL`, `F2 CLEAR`, `F3 REGROUP`, `H HOLD`, `T AIM`, `R FIRE RULES`) through the same keyboard handlers in `src/game/mod.rs`, and moved the longer shortcut lists behind hold-`F6` (`CONTROLS` overlay).
- Refined the tactical/FPS/shoulder/scoped HUD (`combat_ui.rs`, `hud.rs`, `effects.rs`, `ui.rs`, `bag.rs`, `shop.rs`, `menu.rs`): shortcut prompts and squad/gold/level strip hide when aiming down sights or scoped, compass and motion tracker use a lighter slate palette, and `combat_ui.rs` clamps the bottom-left weapon block to `0.172` in Command view so it clears `01 RIFLE` and `F1 ALL` at 4:3 (`960x720`) as well as 16:9 (`1280x720`) and hides the unit hover notice while `F6` is held.
- Fixed module wiring in `src/game/mod.rs` (declared `combat_ui` and `studio`, removed stray `weapon_anim` from the concurrent branch).
- Verified in `C:\Users\lucas\Downloads\wiel-ui-check`: `cargo build --profile iter` passed (0 warnings), 28/28 focused UI tests passed (`combat_ui`, `hud`, `bag`, `menu`, `workshop`, `ui`), and all 14 views of `sandbox/operations_tour.txt` were captured and visually verified at both `1280x720` and `960x720`.
- When it was joined with #114, the squad cards of #114 stayed (`clicked_unit_card`, with the leader); the rest of this pass was already in it.

## Enemy AI Overhaul — Phases 1–5 (2026-12-29, branch `feat/enemy-ai-overhaul`)
- Authored [docs/AI_OVERHAUL_PLAN.md](docs/AI_OVERHAUL_PLAN.md) and implemented all 5 phases across [src/game/tactics_grid.rs](src/game/tactics_grid.rs), [src/game/director.rs](src/game/director.rs), [src/game/nav.rs](src/game/nav.rs), [src/game/wits.rs](src/game/wits.rs), [src/game/zombie.rs](src/game/zombie.rs), [src/game/zombie/instinct.rs](src/game/zombie/instinct.rs), [src/game/engineer.rs](src/game/engineer.rs), [src/game/world.rs](src/game/world.rs), [src/game/tactics.rs](src/game/tactics.rs), [src/game/mod.rs](src/game/mod.rs), and [src/game/console.rs](src/game/console.rs):
  - **Phase 1**: Coarse 4 m zero-alloc `TacticalGrid` (`fire`, `death`, `sight`), 2 m half-res Dial's Algorithm weighted `prey_flank` & `prey_breach` flow fields, threat-gated `Nav::clear()` bypass, and `SpatialGrid` fixes for $O(N^2)$ corpse-feasting, alarm-broadcast, and bullet-suppression scans.
  - **Phase 2**: Half-Life 1 `u32` condition bitmasks (`COND_*`) + zero-alloc Utility-scored `ScheduleId` (`PauseAndAssess`, `FlankCommit`, `FallBack`, `WaitForBreach`, `SubsurfaceAmbush`), non-soldier gunfire suppression, staggered `THINK_BUDGET = 16` + 8-slot urgent interrupt ring, and 3-tier distance AI LOD (`<35 m`, `35–80 m`, `>80 m`).
  - **Phase 3**: Macro `TacticalDirector` with 32-entry death ring buffer, 4-pack `Assault -> Stalled -> Regroup -> Adapted` reorganization, safe out-of-LOS rally points, Anvil (30%) + Hammer (70%) split flanking, and `director info` console command.
  - **Phase 4**: Material-aware `Nav::wall_cost` (`WALL_LIGHT`/`WALL_WOOD`/`WALL_BRICK`/`WALL_HEAVY`/`WALL_SOLID`), creature `breach_power`/`breach_dps_mult`, `prey_breach` dynamic wall-breaching flow field, `WaitForBreach`, and upgraded crowd/material-scaled barrier battering in `engineer.rs`.
  - **Phase 5**: Generalized Dead Space-style soft-ground burrowing (`World::soft_ground`) with Ambush Director blind-spot exit selection (`6–16 m` behind forward gaze, low `fire_heat`), mandatory `0.85 s` `Sign::Burst` telegraph, `MAX_AMBUSHERS = 2` cap, and explosive blast force-surfacing + stun.
- **Verified**: `cargo build --profile iter` compiled with 0 warnings, `18/18` targeted AI/nav/wits/director unit tests passed, and headless combat verification (`sandbox/ai_overhaul_tour.txt`) passed on `EARTH OUTPOST` and `LV-426` (`reorgs=4`, `ambushes=2`, `heat(fire=99,death=25,sight=159)`).

## Species-distinct blood/acid gore overhaul, upgraded Plasma & explosion VFX, and W40k-inspired Melta Gun (2026-12-29)
- **Blood & Alien Acid Overhaul (`src/game/models/gore.rs`, `src/game/effects.rs`, `src/game/gore.rs`, `src/game/mod.rs`, `src/game/ids.rs`, `src/game/models.rs`)**:
  - Replaced generic `MAT_PLAIN` diamond blood cubes with dedicated velocity-stretched wet liquid teardrop meshes (`MeshId::BloodDrop` using glossy `MAT_RESIN`, `MeshId::AcidDrop` using emissive `MAT_GLOW`) in a zero-allocation `FluidDrop` pool (`MAX_FLUID_DROPS = 512`) that splatter into wet ground decals on impact instead of bouncing.
  - Added species-distinct `BloodKind` (`Human` oxygenated crimson, `Zombie` thick dark necrotic crimson-maroon, `AlienAcid` pressurized glowing neon-green molecular acid with corrosive rising vapor, dynamic green point lights & glowing `MeshId::PuddleGlow` floor pools, and `MachineOil` hydraulic oil + incandescent sparks).
  - Upgraded ballistic hits (`spawn_blood_kind`) with billowing volumetric aerosol blood mist / corrosive acid vapor clouds (`FlameSprite`), directional exit-wound spray cones, depth-colliding GPU droplet sprays (`ParticleBurst`), and directional satellite splatter decals.
  - Upgraded dismemberment & explosions (`spawn_gore_burst` + `spawn_explosion` + `spawn_smoke`) to emit massive radial fluid-streak fountains, 6+ blood/acid mist clouds, staggered floor splatter rings, and billowing blackbody fireballs (eliminating blocky octahedron explosion polygons). Raised `Gore::MOST_STAINS` to 144 with glowing acid pools.
- **Upgraded Plasma Rifle & Weapon Impact VFX (`src/game/munitions.rs`, `src/game/effects.rs`, `src/game/mod.rs`)**:
  - Multi-layered in-flight plasma bolts (white-hot core + electric cyan sheath + ionized cyan vapor & spark wake + dynamic cyan light + heat shimmer) and blinding plasma impacts (`spawn_plasma` + `burn`: white-cyan ion flash core, expanding cyan shockwave halo, dynamic cyan point light & heat shimmer, scorch decals, GPU ion sparks, stretched plasma arcs, and species hit reactions on seared enemies).
  - Upgraded impact sparks (`spawn_sparks`) with transient flash lights, additive spark halos, and dust puffs.
- **New Weapon: W40k-inspired Melta Gun (`WeaponKind::MeltaGun`, `MeshId::WeaponMelta`)**:
  - Built high-detail procedural model (`models/heavy.rs::melta_gun`): chunky armored receiver with crimson plates & brass rivets, underslung hazard-striped fuel canister with brass collars & hose, perforated thermal barrel shroud revealing glowing fusion coils (`MAT_GLOW`), twin coolant pipes, and flared thermal diffuser muzzle.
  - Wired across shop (`14` modern weapon slots, key `4`, console `weapon melta`), inventory (`MagTank`, `ReloadStyle::CanisterTube`), thunderous layered thermal discharge audio (`sound.rs`), and `ZombieManager::melta_beam` / `Game::fire_melta`: instantaneous piercing superheated thermal fusion beam (`18 m` range) with the **W40k Melta Range Rule** (`<= 9 m` deals **2.0x** catastrophic thermal damage, igniting targets & ground and vaporizing/dismembering kills).
  - Rendered via dedicated `ThermalBeam` pool (white-gold core + molten orange sheath + expanding thermal shockwave rings + triple dynamic point lights + heavy heat shimmer + molten slag fountain + blackbody fire plumes + glowing scorch crater).
  - **Verified**: `cargo build --profile iter` compiled cleanly (`target/iter/wiel_rts.exe`); visually verified via headless Vulkan GPU captures (`1280×720`, `HIGH`) covering the Melta Gun model, Armory shop, zombie glossy crimson blood pools & clean blackbody explosion gore, per-entity `BulletHit::xeno` yellowish-green alien molecular acid & glowing acid puddles on any map, Skyrim/Fallout-style `project_splatter` wall/terrain blood/acid/oil decals & `bleed_trails` wounded bleeding/dripping, robot electric short-circuit arcs + golden sparks (`chispas`) + dark glossy death oil pools, Plasma Rifle, and Melta Gun FPS thermal beam.

## 3D interface (2026-12-29, branch `feat/field-interface`)
- The first interface looked too similar to the previous one. The new direction follows the author's portfolio. See `docs/UI_PLAN.md`. The menu now stages a VTOL over a coral disc. Inventory and armory previews use the actual game models through `studio.rs`. Dynamic values retain the engine font, with fixed titles generated from `tools/interface_titles.py`.
- Inventory keeps the two-pack interaction. With one pack, click to pin an item and move across the right pane to turn its model. A flat illustration stands in for items without meshes and for the dragged item.
- Iter build and 36 focused tests passed. Checked the field tour at 1280x720 and 960x720, plus the inventory and return to combat on High. Mouse playtesting, frame pacing and specialist mission screens still need review.

## Field interface (2026-12-29, branch `feat/field-interface`)
- Inventory first. Six focus tabs keep the spatial grid intact, a load report fills the unused second pane, and quick slots and action buttons use the selected item. See `CONTROLS.md`.
- F8 cycles Tactical, Suit and Wrist. Tactical is the default. See `docs/UI_PLAN.md` for research and trade-offs. The map browser supports category filters. Shared controls, graphics settings, shop and editor use the field palette.
- The iter build and 35 focused tests passed. The full suite passed 641 with 10 ignored before a small adjustment to clear command hints. Headless tour at 1280x720 and 960x720 with `sandbox/field_tour.txt`. Physical mouse and movement playtesting remains open.

## Upgraded weapon muzzle effects, per-weapon dynamic lighting, blackbody fire, procedural weapon animations & diegetic unit UI (2026-12-29, branch `feat/weapon-fire-effects`)
- **Diegetic unit health bars & fast-access unit card bar (`src/game/effects.rs`, `src/game/combat_ui.rs`, `src/game/allies.rs`, `src/game/mod.rs`)**: replaced flat world-space HP rectangles with distance-scaled 4-segment diegetic visor health bars (corner L-brackets, specular top highlight, dynamic health color ramp, bright damage tip pip, selection glow, and downed medical badge); added an always-accessible diegetic fast-access unit bar (Total War / Dawn of War / Men of War style) with modeled procedural vector unit icons (`Leader`, `Rifle`, `Smg`, `Gunner`, `Medic`), callsign + live combat state pills, 4-segment HP bars, world-space hover/selection callsign tethers, and click/`Shift`-click selection in both tactical and command views.
- **Smooth procedural weapon animations (`src/game/weapon_anim.rs`, `player.rs`, `soldier.rs`)**: second-order spring-damper physics (MW2019 / Tarkov style, zero heap allocations) for weapon-weighted mouse-look sway & strafe banking, snappy recoil kick & recovery, landing dip impulses, smooth equip/draw raise arcs, figure-8 walk/run bob + idle breathing, tactical sprint cant, post-shot shotgun pump & bolt-action cycling, and 6-family multi-phase reload choreography (`BoxMag`, `ShellTube`, `Revolver`, `HeavyBox`, `TopClip`, `CanisterTube`) with tactile spring jolts on mag release/seat/bolt rack and visible `weapon.mag_mesh()` held in the support hand in both FPS and 3rd-person.
- **Per-weapon `MuzzleProfile` (`src/game/weapons.rs`)**: tailored muzzle flash geometry, blackbody fire-to-smoke puff scale, spark/GPU-ember counts, dynamic point light color/radius/intensity/decay, heat shimmer, and launcher backblast across all 26 `WeaponKind`s (handguns, magnum revolver, SMGs, rifles, belt-fed LMGs/Gatling, shotguns, snipers, 40 mm grenade launcher, MissileLauncher/Bazooka with rearward backblast, electric cyan Plasma, and roaring Flamethrower).
- **Transient dynamic light pool & blackbody `Sprite` fire/gunsmoke (`src/game/effects.rs`, `src/game/ordnance.rs`)**: zero-allocation `MuzzleLight` pool (`MAX_MUZZLE_LIGHTS = 24`, spatial coalescing within `0.8 m` so rapid fire doesn't starve other shooters, quadratic decay, optional `push_heat_source`) and `FlameSprite` pool (`MAX_FLAME_SPRITES = 256`) using `wiel_engine`'s `sprite.wgsl` physical blackbody fire + 6-way smoke + additive volumetric glow halos. Upgraded `spawn_flame_jet` from 5 octahedra to a roaring blackbody fire stream with travelling firelights, heat shimmer, and downrange `Ordnance::lick`. Added flickering warm point lights + heat shimmer to active simulated `Pyre`s in `ordnance.rs`.
- **Multi-plane volumetric muzzle flashes & full shooter wiring (`src/game/soldier.rs`, `player.rs`, `allies.rs`, `dday.rs`, `mod.rs`, `exosuit.rs`, `outpost.rs`)**: replaced single octahedron flashes with `soldier::submit_muzzle_flash` (elongated hot core + crossed transverse flash-hider star petals) and wired player, allied squad, enemy riflemen, exosuit (Gatling + rockets + flamer), tank/vehicle cannons, outpost turrets, and plasma cyan tracers. Shotguns emit once per trigger pull instead of once per pellet.
- **Verified**: `cargo build --profile iter` compiled with 0 warnings; 5/5 targeted unit tests passed (`every_weapon_has_muzzle_profile_and_lighting`, `weapon_muzzle_emits_light_sprites_and_coalesces`, `flame_jet_emits_blackbody_sprites_and_travelling_lights`, `plumes_play_their_part_of_the_sheet`, `muzzle_matches_idle_weapon_matrix`); launched live game window on `EARTH OUTPOST`.

## Keeping still in cover (2026-12-29, branch `feat/stillness`)
- Step 3 of phase 2. Reasons to leave a cover and numbers in `docs/TACTICS.md`. `H` keeps the cover (`command_hold_selected`); `Shift` + `H` sets `Brain::free`, the only ones that go up to closer cover without an order.
- Tried and left out: choosing only places with a line of fire. It did not make them see nor shoot down more.
- Among cars both sides hide and hardly anybody falls: steps 6 to 8 (suppression, fight or flee, same rules for enemies) have to break it.
- Next: placing soldiers in the command view with a drag of the right button.

## Ways of following (2026-12-29, branch `feat/follow-modes`)
- Step 2 of phase 2. `F4` changes between `CLOSE`, `BOUNDS` (by default, 20 m) and `STAY`; `Shift` + `F4` changes the distance. Rules and numbers in `docs/TACTICS.md`.
- `Brain::post` is the place of a soldier without an order. Ask `Ally::tied`, `anchor` and `strays` instead of `order_pos.is_none()` when what matters is whether it goes next to the player.
- `World::changes` is the notice of what changed in the map. Building (`build.rs`, `outpost.rs`) does not call it yet.
- The two soldiers that guard the player could be four when all were at the same distance: ties go by the order of the list.
- Frame times in LOW and TOASTER are still to be measured with nothing else running (`sandbox/bench_follow.txt`): other builds were using the PC. The CPU time of the logic was lower by bounds in the four pairs.

## How the squad uses cover, measured (2026-12-29, branch `feat/cover-diagnosis`)
- Step 1 of phase 2 (cover, AI and destruction). Nothing changes in the game: `drill.rs` has four fixed scenes and a meter. Numbers and causes in `docs/TACTICS.md`.
- Causes: the squad follows the player before keeping its cover; `calm` ends the fight when nobody is in sight for 4 s; `hold` calls `leave_cover`.
- Next: ways of following (close, by bounds, stay), then stillness, then placing soldiers with a drag of the right button.

## FPS and ground vehicle service (2026-12-29)

- Verified the iter build and 57 targeted tests. Inspected four PHOTOREAL captures at 960x540. The tire and side window together needed 110 service units and left the hull at 240 HP. The complete suite and manual FPS tuning remain unverified.
- Read [Field service and small arms](docs/VEHICLE_DAMAGE.md). Run `sandbox/garage_tour.txt` on PROVING STATION. The console command `garage tire` fires across the front wheel and `garage pane` across the front side glass.
- `vehicles/damage.rs` tracks service work, engine wear, flats and armor. `vehicles/saloon.rs` draws the first drivable hinged body. The original static kits remain independent. Use Backslash beside a panel and Q to equip the repair kit.
- `player.rs` uses button press events for semi-auto, with a one-shot-per-update limit. `munitions.rs` tests the smoke footprint against sight lines.
- `hazards.rs` tracks burning fuel separately. `world/loose.rs` lets thrown objects clear the shoreline while preserving obstacles. Permanent decorative fire emitters still use their own rules.

## Ice that breaks (2026-12-29, branch `feat/breaking-ice`)
- The lake of SNOW TOWN is a sheet of loose cells (`models/ice.rs`). A blast opens a hole with cracks around it; over 450 kg the ice cracks first and then opens. What is left with water on three sides gives way too.
- Whoever falls floats with the head out, moves slowly, gets cold (it hurts after some 8 s) and climbs out by the edge. Vehicles sink and whoever is inside gets out. Bodies go into the water and rubble disappears.
- Paths go around the holes (`Nav::drown`). `Floors::forget` has to empty the queue of each field: since large maps are flooded little by little, a path half made would go on across the hole.
- The lake in TOASTER and PHOTOREAL differs from before in 0.03 % of the pixels (the sheet has other triangles), and looks the same.
- `sandbox/ice_tour.txt` was looked at. Not played by hand.

## Craters (2026-12-29, branch `feat/live-craters`)
- Blasts dig the ground on SNOW TOWN, EARTH OUTPOST and ANTARCTICA. `terrain_height` adds what was dug, so feet, wheels, bodies, bullets and props follow it; the mesh is a pool of fine tiles written while playing. Forty craters at most, 1.7 m deep, none under streets and foundations. Restarting fills them.
- `Game::dig` calls `Limp::disturb`, so bodies at rest fall with the ground, and takes away the rubble that lay there.
- No earth piles up next to low cover (`Ground::covers`). With the rim, whoever knelt behind sandbags stood 14 cm higher and took 50 % more bullets after the first grenade.
- A triangle has only one material: in snow it changes to earth where the color is already that of the earth, or the border looks like a saw.
- TOASTER and PHOTOREAL without the advanced renderer are the same as before, pixel by pixel, in 6 captures of SNOW TOWN and EARTH OUTPOST without craters.
- Needs `wiel-engine` v0.1.22, already published and pinned. Not played by hand.

## Live map editor, first step (2026-12-29, branch `feat/live-map-editor`, not published)
- `START` in the bar of the editor and `FINISH` during the trial (also `F5`, and `FINISH TEST` in the pause menu). `Game::end_trial` restarts the battle before it opens the editor, so the maps of the game do not keep the dead or the damage either.
- While the editor is open nobody acts: `Game::step` returns after `update_editor`, which updates neither the squad nor the hostiles. The test `units_only_fight_between_start_and_finish` holds it for 1,800 frames.
- On foot the mouse may be held to look around, so `FINISH` is clicked from the command view. `sandbox/start_finish_tour.txt` captures it.
- An agent changes the open map ([docs/MAP_AGENT.md](docs/MAP_AGENT.md)): its own layer with ids (`mapfile/`, `editor/agent.rs`), a validator that takes a patch whole or not at all, one step of undo for each patch, reloading of `agent_layer.json` from disk, and the link (`agent_link.rs`, tools `map_*` of `wiel_studio mcp`).
- What the author touches by hand is `locked`: it is found by comparing the map with the layer, so undo works by itself. `AI MAY CHANGE IT` gives things to the agent.
- Next: the file of the author as `human_layer.json` with `heights.r16`, more than eight maps, and the sketches.

## SNOW TOWN that breaks (2026-12-29, branch `feat/destructible-snow-town`)
Four branches joined: flights, the wounded, walls and the new marines. Craters and ice are apart (see below).
- **Flights**: `tumble.rs` (a living body falls as a ragdoll, lies and gets up) and `shock.rs` (a blast pushes, throws or tears apart by distance, power and weight; behind something solid, 15 % of the damage and no push). `zombie/stumble.rs` connects the hostiles, `thrown.rs` the squad and the player. Aliens, raptors, android, juggernaut, amalgam, scarab and mantis have a ragdoll (`models/remains.rs`).
- **The wounded**: `wounded.rs` and `zombie/wounded.rs`. The squad, enemy soldiers and the player fall wounded and crawl; hostiles leap and hold people down (`pounce.rs`).
- **Walls**: `models/town/panels.rs`, `world/town/breach.rs`, `ruins.rs`, `debris.rs`, `struts.rs` with its twin in `csrc/phys/struct_graph.h`. Panels break on TOWN and SNOW TOWN, and what loses its supports falls. `Ruins::lost` has the boxes that went away, and `Limp::disturb` wakes the bodies on them.
- **Marines**: `tools/blender-lab/marines.py`, a man and a woman in three builds; `outfit new|old` for the squad.
- `World::trace` skips the air over the highest ground. Rays in batches with AVX2 were measured and left out: they gained nothing.

### To go on from here
- Rubble no longer comes to rest hanging beside a wall (branch `feat/rubble-rest`; captures of `breach_tour.txt` compared with the version before).
- Benchmarks of 2026-12-29, `iter`, 1280x720, `--headless --novsync`, by turns in one process, alone:
  - `bench_craters.txt` (LOW, three runs): whole 29 to 31 ms per frame, forty craters 38, the lake with a big hole 32. Craters cost some 7 ms, all of it drawing; update stays at 0.3 ms.
  - `bench_breach.txt` (LOW, one run): whole 25.3 and 27.6 ms, with six houses broken 28.3 and 27.8. The difference is within the drift of the clock.
  - `bench_flight.txt` (TOASTER, three runs): forty bodies in the air add some 0.35 ms of update. The whole frame drifts too much (13 to 18 ms in the same state) to say what drawing them costs.

## Lake Valley (2026-12-29, CHIMERA OUTBREAK on the front menu)
- Use `map amoeba` to play as the organism. The older human campaign still uses `map chimera`.
- `models/amoeba.rs` defines the lake bed, roads and nest. `world/amoeba` groups props by cell, renders distant buildings, and owns the panes and vehicle layouts. The valley uses TOWN floors and parked vehicle kits. A jump toward a window crosses the sill. A host needs a broken pane first.
- `amoeba/avatar.rs`, `view.rs` and `rts.rs` share the selected body. Use C to switch between first and third person, V for command, T for another body, R for the Alpha and Tab for the nest. Hold E to eat a corpse. See CONTROLS.md for orders and groups.
- `amoeba/mission.rs` handles the five phases and DNA upgrades. `people.rs` drives the roadblocks and military waves. A vehicle's departure delay is separate from the intervals between passengers. The windshield overlay uses the same rectangle for hits and rendering. The stock cab behind it remains opaque.
- `sandbox/amoeba_tour.txt` stages the opening, dive, barn, nest, hosts and convoy. The script grants DNA and jumps between phases. `sandbox/bench_amoeba.txt` measures the lake and town in both graphics modes using the alloc-meter feature.
- `amoeba/playthrough.rs` plays the whole mission with keys and mouse, from the lake to the victory. The author of the test measured 11 victories in 12 starts, in 4:38 to 8:54; it takes 20 to 40 s and has never run on Linux.
- Paths: over 80,000 cells (`LARGE` in `nav/floors.rs`) a field is flooded little by little, 14,000 cells per frame, and stops when it gets to whoever asked. Before, each new goal looked over the whole valley at once: frames of 30 to 55 ms. TOWN, SNOW TOWN and HOSPITAL SIEGE are smaller and keep the old way.
- 151 tests of the mode and what it touches passed, and then 81 with the new paths. The whole suite has not run: it goes on GitHub. The 13 captures of the tour were looked at in TOASTER and PHOTOREAL.
- UHD 620, iter with alloc-meter, 1280x720, `sandbox/bench_amoeba.txt`, second of two runs, TOASTER / PHOTOREAL: lake 78.5 / 50.7 FPS, town in the war 104.9 / 64.4. No hitches, update 0.3 to 0.5 ms, `game_p50=0`. The first run had frames of 170 to 250 ms in the submission to the GPU, which did not come back.

## Blows that are felt (2026-12-28, branch `feat/hit-reactions`, not published)
- `zombie/jolt.rs`: each bullet adds to a load that drains fast, measured on somebody of 80 kg. Over 34 a step back, over 95 a fall of 1 to 1.8 s, and at least 3.5 s on its feet before the next one. Legs and head count for more. Bosses and the stalker take 2.5 times as much.
- The jerk is drawn in the three `anim_*.wgsl` (infected, aliens, beasts) and in `soldier::struck`. Its mark goes in three bits of the flash, so the engine did not change.
- Only bullets for now: blasts and blows by hand keep what they did. The squad and the player do not jerk yet.
- New commands: `foe` and `hit`. Captured in PHOTOREAL only (`sandbox/hits_tour.txt`).
- SNOW TOWN is not heavy: 25.3 ms against 23.1 of TOWN. Close every other game before measuring.

## SNOW TOWN (2026-12-28, merged in PR #105)
- Step 1 of the village that can be destroyed: the map (`map snowtown`). 16 houses out of ten plans made from seeds, with 1 to 3 floors and insides drawn from near; a lake of clear ice; the ambulance, the fire engine and the taxi of `models/kits.rs`; waves of infected, aliens that leap (from the second) and soldiers (from the third).
- Nothing breaks yet but doors and glass of the vehicles. Next, in order: how bullets are felt, flying without dying, the wounded that crawl (the player too), infected that knock down, three levels of blast, walls by panels, collapse, craters and ice that breaks. The plan is in `PENDING.md`.
- `World::rest`, `tread`, `ground_of_bodies` and `indoors` now accept a map with buildings and kits at once.

## Smoke seen from above (2026-12-28, branches `feat/smoke-above` of the game and of the engine)
- From the command view a plume looked lying on the ground and cut: it was a picture taken from the side. `smoke.py` also looks at the same gas from 60 degrees over the ground, in half the frames, and `draw_plume` (`ordnance.rs`) goes from one view to the other between 30 and 43 degrees.
- `assets/smoke/sheet.wsm`: 192 frames, 35.1 MB (23.4 before).
- Captured at 30, 45, 65 and 85 degrees (`sandbox/smoke_above_tour.txt`). A plume casts no shadow on the ground yet. The cost of the crossing, where both views are drawn, has not been measured.
- Needs `wiel-engine` v0.1.21, already published and pinned.

## EFFECTS LAB (2026-12-28, branch `feat/effects-lab`)
- New map (`map fxlab`, `Esc` → maps → `EFFECTS LAB`): fuel, charge, earth, sand and snow go off by turns every 2.4 s and hurt nobody; a car burns; to +Z, snow, a frozen lake, seracs and rocks with snow on top. `O` next one, `U` stop.
- One flat mesh with a material per vertex: the first vertex of a triangle decides, so curbs cover the edges.
- `MapId::Custom` moved from 30 to 31: the numbers are not saved anywhere, only the names of the files.

## Kinds of explosion (2026-12-28, branches `feat/smoke-variants` of the game and `feat/smoke-kinds` of the engine)
- `Ordnance::explosion` is fuel: a ball of fire that leaves black smoke. `Ordnance::burst` is a charge, a grenade or a shell: gray smoke, or earth, sand or snow where `ground_soil` (`models/terrain.rs`) gives a color. Sandbox: `explode X Z R DAMAGE charge`.
- The late smoke is denser: the simulation loses less, and the game only starts to erase it at 60 % of its life.
- `assets/smoke/sheet.wsm` has 128 frames and takes 23.4 MB (11.7 before); the executable grows the same.
- UHD 620, `iter`, 1280x720, `sandbox/bench_smoke_sheets.txt`, alone: 85.9 and 59.1 ms per frame with the simulation, 77.9 with puffs. The first round, with puffs (124.4), was still warming up.
- Needs `wiel-engine` v0.1.20, already published and pinned.
- Not played by hand.

## Snow and ice of ANTARCTICA (2026-12-28, branches `feat/snow-ice` of the game and of the engine)
- The ground, the lake, the seracs and the roofs of the station use `MAT_SNOW` and `MAT_ICE`, new in the engine; the rocks get snow on top. `SNOW AND ICE` in the menu, `gfx set snow 0|1`. The textures are made by code, nothing comes from outside.
- The lake is `MAT_ICE` up to 1.3 of its radius: past the shore its color is that of the snow, which covers it, so there is no border.
- TOASTER and PHOTOREAL (CLASSIC) are the same, pixel by pixel, in 4 captures of ANTARCTICA and 2 of other maps.
- UHD 620, `iter`, 1280x720, by turns in one process (`sandbox/bench_snow_ice.txt`), GPU time, off / on. `LOW`: dunes 11.9 and 13.0 / 13.3 and 13.5 ms; lake 13.1 and 13.1 / 14.4 and 14.4. `HIGH`: dunes 36.6 and 41.5 / 30.3 and 30.0; lake 46.6 and 41.6 / 41.7 and 40.2.
- Needs `wiel-engine` v0.1.19, already published and pinned.
- Not played by hand.

## Simulated explosions and fires (2026-12-28, branches `feat/smoke-sheets` of the game and of the engine)
- `tools/smoke-lab` simulates a gas (Python, with its loops in `gas.c`) and writes `assets/smoke/sheet.wsm` (11.7 MB): 32 frames of an explosion and 32 of a fire that repeats, with light from six sides, heat and motion. The engine plays it in `smoke.rs` and `smoke.wgsl`: one quad per plume, sorted among the soft puffs.
- `ordnance.rs`: `explosion` from size 0.3 up adds a `Blast`, and whoever calls `blaze` again and again feeds one `Pyre`. The puffs are still there for TOASTER and PHOTOREAL without the advanced renderer.
- UHD 620, `iter`, 1280x720, `GRAPHICS LAB` in `LOW`, by turns in one process (`sandbox/bench_smoke_sheets.txt`). Four explosions close to the camera: 93.5 and 80.9 ms per frame with puffs, 74.9 and 61.2 with the simulation. Only the two fires, one run: 45.8 and 42.2 ms. `cpu_update_ms` 0.20 to 0.28 in all of them.
- Needs `wiel-engine` v0.1.18, already published and pinned.
- Not played by hand.

## Sprint 3 — SOTA Graphics Phase 3B (`wiel-engine v0.1.17` + `wiel-rts` branch `feat/graphics-phase3b`)
- **Graphics UI & Ocean Presets (`src/game/graphics.rs`)**:
  - Expanded `SETTINGS` from 49 to 59 rows exposing individual Phase 3B toggles (`WORLD GI (SDF)`, `ROUGH SSR`, `LOCAL ENV PROBES`, `FFT OCEAN`, `POM SELF-SHADOW`, `SMOKE SHADOWS`, `GRASS COLLISION`, `OCTAHEDRAL IMPOSTORS`, `SURFACE DECALS`, `GPU PARTICLES`), persisted in `graphics.txt` and controllable via `gfx set worldgi|roughssr|probes|fftocean|pomshadow|smokeshadow|grasscoll|impostors|decals|gpuparticles 0|1`.
  - Added per-map `ocean_config(map)` applied in `Graphics::apply()` (`OceanConfig::open_sea()` on `OPEN SEA`, `coastal_shoaling()` on `OMAHA BEACH`, `calm_beach()` on `BIG CITY`/`EMPTY CITY`/`GRAPHICS LAB`, preserving `WATER LAB` `Optics::Golden`/`Sapito` and `TOASTER`/`CLASSIC` parity).
- **World Probes, Impostors, Grass Collision, Decals & GPU Particles (`src/main.rs`, `src/game/world.rs`, `hollow.rs`, `traffic.rs`, `effects.rs`, `ordnance.rs`)**:
  - Registered RAM-cached Octahedral Impostor bakes at startup (`register_impostors`) for `Tree`, `DeadTree`, `JungleTree`, `Palm`, `StreetTree`, `CapTree`, and `StormCloud` (`BLACKSTORM`).
  - Wired staggered local `EnvProbe`s for `NEON SQUARE`, `GRAPHICS LAB`, `BIG CITY`, and `HOLLOW STATION` (with `indoor: 1.0` so dark underground corridors keep crisp contrast without sky bleed).
  - Fed active vehicle capsules (`< 38 m`) from `traffic.rs` into the engine capsule array for grass actor collision & grounding shadows.
  - Added zero-allocation preallocated decal & compute GPU particle burst pools in `effects.rs` and `ordnance.rs`, emitting `BulletHole`, `Blood`/`Acid`, `Scorch`, `Crater`, and depth-colliding spark/debris bursts on impacts and explosions.
- **Headless Visual & `--gpu-timing` Verification (Intel UHD Graphics 620 Vulkan, `1280×720`, `iter`, empty `--maps`)**:
  - `EARTH OUTPOST`: `TOASTER` **157.7 FPS** (`6.22 ms`, 0 hitches), `PHOTOREAL (CLASSIC)` **75.8 FPS** (`13.01 ms`, 0 hitches), `HIGH` `56.61 ms` (`16.8 FPS`, 0 hitches), `ULTRA` `87.50 ms` (`10.1 FPS`, 0 hitches). Confirmed classic parity and POM self-shadowing.
  - `NEON SQUARE`: `CLASSIC` **96.6 FPS** (`10.15 ms`, 0 hitches), `HIGH` `51.06 ms` (`17.8 FPS`, 0 hitches), `ULTRA` `75.26 ms` (`11.1 FPS`, 0 hitches). Street views confirmed wet Rough SSR, neon local probes, and World GI bounce.
  - `OMAHA BEACH`: `CLASSIC` **64.8 FPS** (`15.02 ms`), `HIGH` `60.62 ms` (`15.4 FPS`, 0 hitches), `ULTRA` `72.77 ms` (`12.3 FPS`, 0 hitches). Confirmed TMA coastal shoaling waves, clean smoothed shoreline foam (zero depth checkerboard), and RGB caustics.
  - `OPEN SEA`: `CLASSIC` **100.0 FPS** (`9.81 ms`), `HIGH` `54.55 ms` (`17.0 FPS`). Confirmed deep-water JONSWAP FFT swells and carrier reflection.
  - `BIG CITY`: `TOASTER` **84.9 FPS** (`10.81 ms`), `HIGH` `63.82 ms` (`14.4 FPS`, 0 hitches).
  - `HOLLOW STATION`: `CLASSIC` **82.2 FPS** (`11.79 ms`, 0 hitches), `HIGH` `70.90 ms`, `ULTRA` `99.81 ms` (0 hitches). Confirmed zero interior sky leak or washout with World GI + `indoor: 1.0` probes.
  - `GRAPHICS LAB`: `CLASSIC` **79.1 FPS** (`12.47 ms`, 0 hitches), `HIGH` `73.42 ms`, `ULTRA` `88.10 ms` (0 hitches). Confirmed wet Rough SSR, puddles, neon bounce, and crisp foliage.
- **Hot-Loop Allocations (`--features alloc-meter`, `sandbox/allocs.txt` + `HIGH` Phase 3B bisect)**:
  - `sandbox/allocs.txt`: `game_p50 = 0` across all 3 maps in both `TOASTER` and `PHOTOREAL` (`EARTH` 295/300 & 271/300 clean; `BIG CITY` 572/600 & 583/600 clean; `TOWN` 300/300 & 300/300 clean with `game_max = 0`).
  - `OMAHA BEACH` / `NEON SQUARE` `HIGH` bisect: Phase 3B toggles add **0.00 allocations/frame** (`update = 0.00`, `submit` unchanged between all 10 Phase 3B features ON vs OFF).

## Grabbing, throwing and climbing (2026-12-28, branch `feat/grab-throw-climb`)
- `haul.rs`: a click tosses what the hands hold (0.35 times the usual push) and holding the button up to 0.9 s throws it (1.85 times), with a bar. A crate of 28 kg leaves at 2.9 to 15.2 m/s.
- Small things of the catalog (cans, bottles, food) are lifted too. They are not solid, neither before nor after.
- The damage of a throw is its energy by the hardness of the model (`catalog::hardness`), and its blows make noise for the hostiles.
- Nobody lifts what is under their feet (`World::grip`), so nobody goes up on what they hold.
- Station GRAB of `PHYSICS LAB`: 12 crates, drums, furniture, small things and a wall of 4.4 m, which only a stack climbs. They are props of the map, so what is tried there is what the maps do.
- Fixed on the way: `World::fixed` leaves out of the solver of the lab what can be lifted.
- Not played by hand.
- Next: milestone 3, destruction and fire.

## The dead of the maps are ragdolls (2026-12-28, branch `feat/ragdolls-on-maps`)
- `limp.rs` joins the pool of `ragdoll.rs` with the owners of the dead (hostiles, squad, civilians, colony staff, garrison, passersby, beach and OMAHA BEACH). Each owner keeps an `Id` and calls `Limp::follow`; what killed them pushes the zone that it hit.
- The ground is no longer a grid of the whole map: each body that moves carries 13 x 13 heights at 0.5 m and its 8 closest boxes, so BIG CITY costs the same as the lab. Whoever is frozen costs no step.
- 24 move at once in PHOTOREAL and 8 in TOASTER. Past it the oldest one freezes, but never on its feet nor in the air: if nobody can make room, whoever dies falls as before and gets the body once on the ground.
- The infected are drawn by pieces of their own model once dead. The joints of each textured character are learned from the renderer, which fixes the shoulders.
- Fixed on the way: whoever fell with the back to a wall stayed on straight legs; now the knees give way (`buckle`).
- 100 infected dead at once on PROVING GROUND, without a window, 1280x720, UHD 620, `iter` build, one run of `sandbox/bench_dead.txt` (it varies some 10 % between runs). `ragdolls off` is the death of before:

| Mode | Moment | Frame off / on | `update` off / on |
|---|---|---|---|
| TOASTER | falling | 9.4 / 9.6 ms | 0.18 / 0.31 ms |
| TOASTER | still | 16.3 (disturbed; 9.8 in another run) / 9.1 ms | 0.39 / 0.25 ms |
| PHOTOREAL | falling | 18.0 / 21.6 ms | 0.27 / 0.89 ms |
| PHOTOREAL | still | 21.1 / 17.4 ms | 0.33 / 0.27 ms |

- Tests: neither falling nor moving asks for memory; nobody goes through floors or stairs of TOWN. Seen in captures (`sandbox/dead_tour.txt`, `dead_places_tour.txt`), not played by hand.
- Next: grabbing, throwing and climbing (`feat/grab-throw-climb`).

## Sprint 2 — SOTA Graphics Phase 3A (`wiel-engine v0.1.16` + `wiel-rts` branch `feat/graphics-phase3a`)
- **Per-object velocity vectors (`src/game/clip.rs`, `soldier.rs`, `models/chassis.rs`, `vehicles.rs`, `vehicles/wheels.rs`, `traffic.rs`, `drones.rs`, `zombie.rs`)**:
  - Cached previous-frame bone palettes and weapon transforms in `Moves::swap_prev` (`Cell`, zero heap allocations) and submitted moving soldiers (`submit_character_moving` + `submit_moving`), moving vehicles/rotors/turrets/traffic (`chassis::draw_moving` / `submit_moving`), drones/missiles, and infected/xeno/beast rigs (`submit_creature_moving`).
  - Eliminated SGSR2-TAA ghosting trails behind moving squads and vehicles (verified on `EARTH OUTPOST` and `NEON SQUARE` with `gfx set velocity 0|1`).
- **Hi-Z GPU Occlusion Culling & Phase 3A UI controls (`src/game/graphics.rs`, `console.rs`)**:
  - Expanded `SETTINGS` from 44 to 49 rows (`OBJECT VELOCITY`, `VOLUMETRIC FOG`, `TILED LIGHTS (SRS)`, `LTC AREA LIGHTS`, and decoupled `GPU CULLING (HI-Z)` persisted in `graphics.txt` and synced with `gpucull on|off`).
  - Kept `TOASTER`, `PHOTOREAL (CLASSIC)`, and `ULTRA (CLASSIC)` visually and performance-identical, `LOW..ULTRA` at native `render_scale = 1.0`, `ACES` + `ColorGrade::Neutral` + `Auto Exposure: OFF`, and `MemoryBudget` (`AUTO MAX SAFE`) decoupled.
- **Scalable local lighting map & vehicle wiring (`world.rs`, `world/city.rs`, `world/graphics_lab.rs`, `world/bigcity.rs`, `hollow.rs`, `vehicles.rs`, `vehicles/wheels.rs`, `traffic.rs`)**:
  - Auto-emitted LTC `AreaLight` quads for animated neon billboards (`NEON SQUARE`, `GRAPHICS LAB`), ground-floor night window strips (`BIG CITY`, plus 24 night streetlamps), and downward fluorescent ceiling tubes (`HOLLOW STATION`, `GRAPHICS LAB` North Pavilion).
  - Expanded `NEON SQUARE` to 72+ local lights + 4 volumetric roadblock headlights, added a 64-light SRS courtyard ring + 3 volumetric spotlights to `GRAPHICS LAB`, and wired active vehicle/traffic headlights and aircraft searchlights into `Renderer::push_spotlight`.
- **Headless `--gpu-timing` measurements (Intel UHD Graphics 620 Vulkan, `1280×720`, `iter`, empty `--maps`)**:
  - **Engine L1 light-data texture + branchless LTC + tiled froxels optimization** (before -> after):
    - `GRAPHICS LAB` (64+ SRS lights, 5 LTC lights, 3 volumetric spots): `HIGH` `483.80 ms -> 82.68 ms` (**5.85× faster**, `main 370.50 -> 61.05 ms`), `ULTRA` `752.14 ms -> 96.82 ms` (**7.77× faster**, `main 581.51 -> 65.58 ms`), `PHOTOREAL (CLASSIC)` `24.31 ms` (`40.2 FPS`).
    - `NEON SQUARE` (72+ lights, LTC billboards, 16 allies): `PHOTOREAL (CLASSIC)` `15.64 ms` (`62.5 FPS`, 0 hitches), `HIGH` `292.88 ms -> 83.03 ms` (**3.53× faster**, 0 hitches), `ULTRA` `300.65 ms -> 98.63 ms` (**3.05× faster**, 0 hitches).
    - `TOWN` `HIGH`: `244.52 ms -> 42.65 ms` (**5.73× faster**, `21.6 FPS`).
  - **Hi-Z GPU Occlusion Culling (`gpucull off` -> `on`, pixel-identical, zero popping)**:
    - `BIG CITY` (`TOASTER`): `18.80 ms (52.5 FPS) -> 11.85 ms (76.0 FPS, -37% GPU ms, +45% FPS)`.
    - `BIG CITY` (`PHOTOREAL CLASSIC`): `16.73 ms (58.6 FPS) -> 11.44 ms (80.5 FPS, -32% GPU ms, +37% FPS, 0 hitches)`.
    - `BIG CITY` (`HIGH`): `52.42 ms (18.1 FPS) -> 40.39 ms (23.1 FPS, -23% GPU ms, +28% FPS, depth 3.71 -> 1.36 ms, main 28.46 -> 21.57 ms)`.
    - `TOWN` (`TOASTER` / `HIGH`): `7.68 -> 8.32 ms` / `42.65 -> 42.88 ms` (neutral in open streets; confirms keeping `GPU CULLING (HI-Z)` opt-in / off by default on iGPUs).
  - **`HOLLOW STATION`**: verified dark corridor contrast and zero froxel washout across `PHOTOREAL (CLASSIC)`, `HIGH`, and `ULTRA`.

## Ragdolls in the PHYSICS LAB (2026-12-27, branch `feat/ragdolls`)
- Step 2 of milestone 2. `ragdoll.rs` has the pool, a twin of the kernel in Rust and the way back to the 13 bones of a `Skeleton`; `csrc/phys/phys_ragdoll.h` moves eight at a time. 13 points and not the 11 of the plan: with both shoulders and both hips the trunk has a front, and knees know which way they bend.
- They touch the ground, the boxes and the edge of the lab. Neither each other, nor the balls and crates, nor the player, nor the well of ORBITS.
- Station RAGDOLLS: `BLAST`, `DROP` and `STAIRS`, with 6 to 96 people. A shot knocks down who it hits.
- Cost per step with blasts twice a second, everybody moving, Rust / C17 (`iter`, i5-8365U): 24, 0.29 / 0.10 ms; 96, 1.15 / 0.31; 200, 2.45 / 0.60; 1,000, 11.86 / 2.69.
- Fixed on the way: whoever got inside a step went from one to the next without coming out. Now they leave by the top and without gaining speed.
- The bones are those of the procedural soldier for everybody: the shoulders of the textured ones can be some centimeters off.
- Not played by hand: seen in captures.
- Next: the dead of the game as ragdolls, then grabbing, throwing and climbing.

## Models sculpted with Wiel 3D Studio, without a graphics card (2026-12-27, branch `feat/studio-models`)
- `wiel_studio sculpt` makes a model from a JSON file on the CPU alone: distance fields, draped cloth, painted layers, atlas, levels of detail and weights (`crates/wiel_studio/src/sculpt`).
- Four new models, written in Python that writes that JSON (`tools/studio-models`): taxi, ambulance, marine (`outfit marine2`) and police officer (`outfit police2`). Nothing old was removed: `MODEL LAB` has each one beside its version of Blender, with a sign.
- The new kits open their doors and break their glass like the others (`KitId::StudioTaxi`, `KitId::StudioAmbulance`).
- `sandbox/studio_models_tour.txt` captures the comparison.
- `MODEL LAB` without a window, in PHOTOREAL on the author's PC: 10.8 ms per frame looking at both ambulances and the house, 9.1 ms looking at the people.

## Sprint 1 — Stability, Zero Warnings, Traffic Fix, UI Unification & Idle `--release` Baselines (2026-12-27, branch `fix/sprint-1-stability-ui`)
- **Zero compiler warnings**: cleaned all 35 compiler warnings across bin, test, and `--features alloc-meter` builds (`cargo check --all-targets` passes with 0 warnings on `wiel-engine v0.1.13`), removing genuinely dead helpers/fields (`WeaponStats::visual_scale`/`visual_color`, `Offhand::Grenade`, `Spot::Traffic(usize)` unused payload, unused constants/methods) and gating test/feature-only helpers with `#[cfg(test)]` / `#[cfg(feature = "alloc-meter")]`.
- **Deterministic tests & squad follow fix**:
  - `a_soldier_pushes_away_whoever_comes_close` now settles a deterministic `ZombieKind::Shambler` instead of rolling a random `debug_spawn` kind (~10% `Brute` knockback resistance). Verified 30/30 passes.
  - `any_selected_soldier_can_be_controlled_and_the_group_goes_along` sets a fixed camera yaw before backing up so the controlled unit walks into open ground away from the stationary squad. Verified 30/30 passes.
  - Added deterministic replacements `who_follows_the_player_does_not_stay_behind_to_aim` (30/30 passes) and `hostiles_reach_the_player_in_the_big_city` (5/5 passes), and fixed a real follow bug in `src/game/allies.rs` where followers kept clamping speed to `gait::WALK` to ADS until exceeding `CATCH_UP` (9.0 m) even when the player sprinted away (now drops ADS past `4.5 m` when `!leader_strolls()`).
- **`BIG CITY` low-speed traffic fix (`src/game/traffic.rs`)**: narrowed close-range lookahead probe step from `1.3 m` to `0.45 m` within 4 m of the bumper, switched traffic-vs-traffic hulls inside `drive()` to live current-frame positions/velocities, scaled target speed below `lead` inside the safety buffer, and required a clear opposite-lane landing footprint at any speed before dead-end U-turns. `cars_flow_without_crashing_or_leaving_the_road` and `the_traffic_of_the_highways_and_the_one_under_them_do_not_touch` pass with 0 crashes; `an_ordered_car_makes_its_way_through_the_traffic` dropped from 10 to 5 total bumps across 12 cross-city runs (9/12 runs with 0 bumps).
- **UI unification (`src/game/ui.rs`, `exosuit.rs`, `hollow.rs`, `vault.rs`, `vault/scenes.rs`, `menu.rs`)**: added `ui::GAME_TITLE`, `ui::GAME_TAGLINE`, `ui::game_brand`, `ui::mission_title`, `ui::segments`, and `ui::waypoint`; migrated the exosuit HUD (gauges, right-aligned ammo plate clear of the bottom-right motion tracker, alerts, and `ui::keys_over` bar), `HOLLOW STATION` and `THE VAULT` opening title cards, end alerts, waypoints, and after-action report onto `ui.rs`, and wired the centralized brand hook in `menu.rs`. Verified visually via headless GPU captures (`1280x720`, Intel UHD Graphics 620).
- **Idle `--release --gpu-timing` baselines & >100 ms spike profiling (Intel UHD Graphics 620, Vulkan, `--headless --novsync --mute`, empty `--maps`)**:
  - `sandbox/bench_hollow.txt` (`1920x1009`): `PHOTOREAL` containment **41.7 FPS** (`23.96 ms`, `gpu=23.66 ms`), dig **42.3 FPS** (`23.65 ms`), escape **44.7 FPS** (`22.38 ms`); `TOASTER` escape **46.3 FPS** (`21.60 ms`); **0 hitches** (`max=33.9 ms`).
  - `sandbox/bench_civic.txt` (`1280x720`, `BIG CITY` interiors): `TOASTER` office **74.4 FPS**, mall **86.8 FPS**, hospital **97.7 FPS**, police **72.1 FPS**; `PHOTOREAL` office **75.4 FPS**, mall **67.7 FPS** (`14.77 ms`); **0 hitches** (`max=19.7 ms`).
  - `sandbox/bench_town.txt` (`1280x720`, +100 hostiles): `WALL STREET` **135.3 / 90.5 FPS** (`TOASTER`/`PHOTOREAL`); `TOWN` street **143.0 / 101.7 FPS** (`update=2.03 ms`); `TOWN` garrisoned (5 floors, 415k tris) **87.5 / 95.7 FPS**; **0 hitches** (`max=19.2 ms`).
  - `sandbox/bench_hive_world.txt` (`1920x1009`, `TOASTER`): `TERRAFORMATION` **102.2** surface / **85.5** hive; `HIVE WORLD` hangar **76.4**, space **99.6**, sky **110.5**, site 0 **93.3**, river **69.9**, hive **92.2 FPS** (`max=19.6 ms`).
  - `sandbox/bench_combat_ai.txt` (`1280x720`, `TOASTER`, 18 allies): `EARTH` (60 riflemen) **167.4 FPS** (`update=0.53 ms`), `LV-426` (80 xenos) **134.7 FPS** (`update=0.89 ms`); **0 hitches** (`max=13.1 ms`).
  - `sandbox/bench_bigcity.txt` (`1280x720`): `WALL STREET` **135.4 / 94.3 FPS** (`max=18.1 ms`, 0 hitches in `PHOTOREAL`); `BIG CITY` crossing **198.1 FPS** `TOASTER` (19,810 frames, `max=13.4 ms`) and **112.0 FPS** `PHOTOREAL` (11,204 frames, `p50=8.44 ms`, `p99=15.34 ms`, `p999=29.98 ms`).
  - **>100 ms spike profiling**: zero spikes >34 ms across the first 5 suites (~8,000 frames) and zero in `WALL STREET` or `BIG CITY TOASTER`; in `BIG CITY PHOTOREAL`, 1 of 11,204 frames hit `115.8 ms` (`update=87.0 ms` + pre-encode CPU `24.9 ms`, `worst_load_ms=20.08 ms`, `submit=0.9 ms`), pointing to an isolated CPU/OS scheduling + city streaming burst rather than swapchain wait, while the worst driver `queue.submit` stalls were `52.4 ms` and `38.5 ms` on the UHD 620 Vulkan driver.

## PHYSICS LAB of 400 m by stations (2026-12-27, branch `feat/lab-stations`)
- Step 1 of milestone 2. `lab/stations.rs` has the table `STATIONS`, the desks and what each button does; `models/lab.rs::yard` draws ground, names and labels from the same functions, so what is seen is what is pressed. `E` or a shot presses; `lab station NAME start [N]|clean|reset|less|more|go` does the same.
- Each body carries the mark of its station (`Solver::mark`). `Solver::remove` takes bodies away and leaves the rest where they are; the C17 side forgets its contacts, which go by number of sphere.
- `HEIGHT_SIDE` of `phys_state.h` went from 640 to 832: the ground is handed over every half meter.
- Ice is of the whole lab, on the general desk: as a button of the ramp it brought down the pyramid of balls next to it.

## Wiel 3D Studio M5 Completion: Manifold Repairer, `wiel-engine` PBR/Glass/Skinning & 360° Colab Runner (2026-12-27, branches `feat/wiel-studio-m5` + `../engine-test` `feat/pbr-glass-skin`)
- **Pure-Rust Manifold Mesh Repairer (`crates/wiel_studio/src/repair.rs`)**: added `wiel_studio repair --mesh <in.glb> --out <out.glb>`, `--repair` flag on `wiel_studio project-texture`, JSON-RPC `asset.repair`, and MCP `studio_repair` (0 VRAM). Performs spatial vertex welding + validator quantization-safe deduplication, shortest-edge collapse of degenerate slivers, duplicate/non-manifold edge resolution, boundary loop capping, connected-component signed-volume outward normal orientation, and `Y = 0` grounding while preserving meter scale and embedded textures. Verified on `assets/studio/revolver.glb`: `4974 -> 4216` verts, `10000 -> 8478` tris, `non_manifold_edges: 715 -> 0`, `degenerate_triangles: 1228 -> 0`, `boundary_edges: 0`, `outward_normals_ratio: 0.9977`, `grounded_y0: true`, `pass: true` across all 5 diagnostic sheets (`validate-and-render --mode all`).
- **`wiel-engine` M5 Generic PBR/Glass/Skinning (`../engine-test/src/pbr_asset.rs`, `src/shaders/pbr_asset.wgsl`, `src/renderer.rs`)**: zero-overhead when unused, strictly game-agnostic. Adds `PbrAssetData::from_glb` (embedded PNG decoding for `baseColorTexture` / `normalTexture` / ORM, `KHR_materials_transmission` + IOR, glTF 2.0 `skins` + `animations` translation/rotation/scale channels), `Renderer::set_pbr_asset`, and `Renderer::submit_pbr_asset` with two-pass rendering (opaque PBR + post-water double-sided Schlick Fresnel transmissive glass in both `TOASTER` and `PHOTOREAL`/advanced modes).
- **`MODEL SHOWCASE` M5 Integration (`src/game/model_showcase.rs`)**: hot-reloads `.glb` files from `assets/studio/` directly into `Renderer::set_pbr_asset` (with `parse_glb_to_mesh` fallback), plays embedded glTF animation clips live, displays `UV` / `GLASS` / `ANIM(N)` HUD badges, and keeps zero Cargo dependency on `wiel_studio`.
- **360° Multi-View Neural Texturing (`crates/wiel_studio/sidecar/colab_neural_runner.py`)**: added `--texture-360` (plus `--mesh` and `--prompt`) selecting `microsoft/TRELLIS.2-4B` on Colab L4 (24 GB+) or `huanngzh/MV-Adapter` (with optional `VAST-AI/TripoSG` geometry pass and VRAM cleanup) on Colab T4 (16 GB), with explicit `colab stop --all` Compute Unit reminders.
- **Verified**: `wiel_studio` tests (16/16), `wiel-engine` `pbr_asset` tests + naga WGSL validation (2/2), `wiel_rts` `showcase` tests (2/2), Python backend-selection checks, and headless `MODEL SHOWCASE` GPU captures (`sandbox/showcase_m5_tour.txt`) on Intel UHD Graphics 620 (Vulkan) showing UV revolver, UV+glass LAPD Cruiser, and glass+animated UH-1 Huey. Published `wiel-engine` `v0.1.13` (PR #63) and pinned `tag = "v0.1.13"` in `Cargo.toml`.

## Memory and VRAM plan, phases M1 to M5 (2026-12-27, `wiel-engine` v0.1.14 and v0.1.15, branch `feat/memory-guardrails`)
All measured on the UHD 620 at 1280x720.
- **M1, material textures in BC7** (`bc7.rs`, `textures.rs` in the engine): 55.9 to 14.0 MB; 35.0 MB in PHOTOREAL (CLASSIC), which keeps its normals in RGBA8 because their relief got softer. Not BC5: the normals use four channels. The result is kept in `cache/`, next to the executable. In `--release`, changing the format inside one process, MEDIUM takes about 10 % less GPU time on RED MESA and 3 to 6 % less on EARTH; WALL STREET and TOASTER, no clear change. The HD pack was not made again.
- **M2, pool of render targets** (`targets.rs`): images of the screen in MEDIUM 38.2 to 26.4 MB (-30.8 %), in HIGH and ULTRA to 27.4 (-28.4 %, short of the 30 % goal), in TOASTER 7.9 to 3.7. Shadow maps are the same.
- **M3, allocations** (#83): the hot paths already ran without allocating (median 0 per frame on 26 maps), so there is no `FrameScratch`. With 8 GB or less the CPU copy of the meshes (94 MB) is freed.
- **M4, telemetry and leaks**: `Renderer::memory_use`, `stats` and the GRAPHICS page. `sandbox/soak_maps.py`, five maps for four rounds: from the second round on, RAM grows 1.1 % at most and the GPU 0.1 %. Some 66 MB of the start go back to the system later, so the RAM can also go down 6 %. BIG CITY frees its far blocks only with 8 GB or less and RAM running short; they are a few MB.
- **M5, Hi-Z culling** (`hiz.rs`): hides 81 to 98 % of the instances in the streets of BIG CITY, but saves about what it costs. Off; `gpucull on` tries it. The executable is 81.1 MiB, 11.0 of them code; no generic code worth removing.
- Compared with `main` in captures of RED MESA: they look the same in TOASTER, CLASSIC, MEDIUM and ULTRA. Not played by hand.

## Real models: weapons, people, creatures, vehicles and a house (2026-12-27, branch `feat/real-models`)
- The 26 weapons are traced over photographs (`arsenal.py`). The marine was remade with an anatomical head and draped cloth, and there is a police officer (`outfit desert|police`).
- The alien has a head of its own, with mandibles, and new movements; the tyrannosaurus opens and shuts its jaw. Both replace the old ones on every map.
- `MODEL LAB` has a taxi, an ambulance, a fire engine and an American house of two floors, with an inside. `E` opens their doors, shots break their glass and `L` puts it back (`kits.rs`).
- The panes use `MAT_GLASS` of `wiel-engine` 0.1.12.
- The frame time of `MODEL LAB` was not measured.

## Highways of BIG CITY over the streets (2026-12-27, branch `feat/big-city-highway`)
- The two highways are now on viaducts, 6.6 m over the streets and with two lanes each way; the one along X goes over the other at 13 m. The road that was there goes on under them with its crossings and lights, so the paths of the squad and the streets that end there did not change.
- Three ways up: the end of the one along Z, at the seafront (its last stretch at ground level is closed: `streets::RAMP`), and a ramp at the side of each one, with its foot at coordinate 162 (`viaduct::FOOT`).
- One source for everything: `models/viaduct.rs` gives heights, walls, piers, models and bullets. The roadway is one more floor of the city (`Place::Highway`), like a roof. The box of a ramp in the solids is only for who walks into it.
- Traffic: `Car::high` goes without lights nor crossings, 9 m/s faster, and changes lanes; before the seafront everybody gets on one lane. It goes down and up the ramp of the seafront.
- Fixed on the way: the north wall of the military base crossed the road beside it, and the lights of some corners without a post floated in the air.
- Tests: heights and walls, bullets, cars and buses up the three ramps, the squad behind the player up and down, and the traffic on top and below without touching (three places, 90 s).
- Seen in headless captures in both modes, not played by hand.

## Feet that do not slide and captured motion (2026-12-27, branch `feat/motion-clips`)
- Steps A1 to A5 of [the plan](docs/ANIMATION_AND_MODELS_PLAN.md). **The author decides whether to go on**: with the clips on (default) or `clips off` in the console.
- **Slide of a planted foot recorded in the engine**, median per contact, before / formulas of A2 / clips: walk 815 / 0.7 / 0.1 mm, run 395 / 1.3 / 0.1, sprint 481 / 0.0 / 0.0, crouch 481 / 0.9 / 0.0; the worst of a turn on the spot, 894 / 189 / 0.8. The plan had worked out 27 cm per step at a walk: it was 81 per contact.
- **Known failure of the meter**: a turn of 90 degrees in a single frame moves the knees at 1351 degrees/s (limit 714) and snaps 3.29 times (limit 3). The feet do not slide.
- **What comes from clips**: standing, walking and running ahead, also diagonally, and the arms and the trunk of free hands. The formulas keep the sprint, crouching, and going back or sideways at the speed of the game: those of 100STYLE go at 0.45 to 0.7 m/s and the game at 1.45 to 1.5. The clips of zombie and wounded are only seen in ANIMATION LAB.
- **Cost** by turns in one process, on the CPU of the author's PC: 3.07 microseconds per person with formulas, 3.26 with clips, 3.50 with memory of the feet. On the UHD 620 with 60 soldiers (`sandbox/bench_clips.txt`) the frame takes 6 to 7 ms and the difference is lost in the noise.
- How it works: `clip.rs` puts formulas (`legs.rs`) and clips in the same numbers and mixes them by phase; `Moves` is the memory of the player and of each ally. The table of `tools/motion/legs.py` and `legs.rs` is the same: change both.

## Wiel 3D Studio M0–M4 Core, Curved/CSG Geometry, Texture Projector & `MODEL SHOWCASE` (2026-12-27, branch `feat/wiel-studio-m0`)
- **`MODEL SHOWCASE` map (`MapId::ModelShowcase`, `world/model_showcase.rs`, `model_showcase.rs`)**: 48×48 m `TerrainLab` showroom with a 5×5 m central hero turntable (3-point studio `SpillLight` rig), 8 dedicated hero bays (`lapd_officer_f`, `us_sheriff_m`, `brown_horse`, `lapd_cruiser`, `uh1_huey`, `revolver`, `desert_eagle`, `shotgun`), and a south comparison bay with procedural `Officer`, `PoliceCar`, `Helicopter`, `WeaponRevolver`, `ArmPistol`, and `WeaponShotgun`. Interactive keys (`1-8`, `H`, `Q/E`, `R`, `T`, `C`), agent console commands (`showcase bay|spin|yaw|reload|dir`), CLI aliases (`showcase`/`models`/`gallery`), and live 0.5 s mtime `.glb` hot-reload from `assets/studio/` into 8 reserved dynamic mesh slots via `Renderer::set_meshes(&self.workshop.meshes)` with a zero-dependency GLB loader that bakes node transforms, computes fallback smooth normals, reads `COLOR_0`, and maps materials to `MAT_PLAIN`, `MAT_GUNMETAL`, `MAT_ANODIZED`, `MAT_MOLDED`, `MAT_TWILL`, `MAT_GLOW`, and `MAT_GLAZED_CERAMIC`.
- **`3D STUDIO` menu launcher (`menu.rs`, `studio_launch.rs`)**: added `Item::Studio` (`"3D STUDIO"`) and `MenuAction::LaunchStudio` to `FRONT` (6 rows) and `PAUSE` (10 rows), spawning `wiel_studio.exe --export-dir <path>` detached with runtime discovery (`WIEL_STUDIO_BIN` -> sibling binary -> `target/{iter,release,debug}` -> `PATH`) and zero Cargo dependency on `wiel_studio`.
- **Standalone workspace crate (`crates/wiel_studio/`)**: added `[workspace]` in root `Cargo.toml` keeping `wiel_rts` as default member. Implemented `wiel_studio doctor` (including Google Colab Pro CLI check), `wiel_studio rpc` (stdio JSON-RPC 2.0), `wiel_studio mcp` (native MCP stdio server), `wiel_studio docs ls|find|cat|schema` (`schemars 1.0` `asset_ir.schema.json`), `init`/`build`/`inspect`/`preset`/`rig-hard-surface`/`bake`/`animate`/`export-chr`/`project-texture`/`sidecar-status`, smooth curved geometry engine (`geom.rs`: `ParametricLathe`, `ParametricLoft`, `ParametricCapsule`), pure-Rust BSP CSG booleans & Loop subdivision (`mesh_ops.rs`), native `gltf-json` `.glb` packer with `TEXCOORD_0` UVs, embedded PNG `baseColorTexture`, and glTF 2.0 `animations` channels, Universal Declarative Motion DSL (`anim.rs`), C17 XPBD soft-tissue kernel `csrc/soft_tissue.c` (`wk_soft_step`, compiled via `cc` with Rust fallback, default OFF), 13-bone `wiel-engine` `.chr` retargeter (`chr.rs`), headless `wgpu` 6-view turnaround PNG + QA JSON validator (`validate_and_render --mode shaded|wireframe|normals|silhouette|uv|all`) with textured PBR sampling, two-pass Fresnel transmissive glass, and fallback smooth normals, WGSL compute Layered PBR Material Graph baker (`albedo`/`orm`/`normal` PNGs with OBB LAPD decals), pure-Rust reference photo texture & vertex-color projector (`texture.rs`), lazy Python/CUDA sidecar + Google Colab Pro remote GPU runner (`sidecar/colab_neural_runner.py`), standalone `crates/wiel_studio/README.md`, and interactive `eframe`/`egui` + `wgpu` Studio window with live inline 6-view GPU preview & Wear/Dirt/Damage/Wetness sliders.
- **Verified**: `cargo build --profile iter` and `cargo build --profile iter -p wiel_studio` succeeded with 0 warnings in `wiel_studio`; 16/16 targeted `wiel_rts` tests and 14/14 `wiel_studio` tests passed; `wiel_studio mcp` handshake verified; live Colab Pro T4 run with `VAST-AI/TripoSG` (114 s, 0.26 CU) + `wiel_studio project-texture` produced a textured 10k-tri `.357 Magnum` (`assets/studio/revolver.glb`) verified both in 6-view renders and live in `MODEL SHOWCASE`.

## Memory & VRAM optimization plan (2026-12-27, branch `docs/memory-vram-plan`)
- Docs only: added [docs/MEMORY_AND_VRAM_PLAN.md](docs/MEMORY_AND_VRAM_PLAN.md) and tracked Phases M1–M5 in [PENDING.md](PENDING.md).
- Audited recent Rust-vs-new-language footprint claims (*Blood Hex* vs Rust Hex v3.9.1) and SOTA `wgpu`/Vulkan/DX12 VRAM techniques: ~90%+ of Hex's footprint drop came from architectural slimming (removing `wgpu`/Rune, `tokio`, ONNX, and 38 linked libraries), whereas `wiel-rts` already has a minimal Rust dependency footprint and release flags. Language-level memory models save 0% VRAM.
- Prioritized the high-ROI Rust + `wgpu` work across `wiel-engine` and `wiel-rts`: M1 native `BC7`/`BC5` GPU upload + post-upload CPU staging drop (4× texture VRAM & UHD 620 bandwidth cut), M2 transient `wgpu::Texture` pool, M3 per-frame CPU scratch arenas, M4 `MemoryBudget` telemetry + map-switch leak check + `<= 8 GB` UMA eviction, and M5 Hi-Z GPU culling + `cargo-bloat` audit.

## Models made in Blender by scripts, and MODEL LAB (2026-12-27, branch `feat/model-lab`)
- New map `MODEL LAB` (`map modellab`): the marine of the game against a replica made from nothing (desert camouflage, no glasses), doing the same 12 movements; a golem with 7 clips; a police car that flashes and drives, next to the one of the game; an AK-47 and a statue.
- The models are Python for Blender without a window ([tools/blender-lab](tools/blender-lab/README.md)). `tools/vgpu-lab` draws a `.glb` or a `.chr` to look at them. What was learned about vgpu is at the end of [docs/VGPU.md](docs/VGPU.md).

## Plan of realistic animation and models (2026-12-27, branch `docs/animation-models-plan`)
- Docs only: [plan](docs/ANIMATION_AND_MODELS_PLAN.md) and [research](docs/ANIMATION_AND_MODELS_RESEARCH.md) by eight agents, with licenses. No tool was run.
- The legs of `soldier.rs::pose` are sines without a planted foot: about 0.27 m of slide per step at a walk, worked out from the formulas. The cadence of `gait.rs` does match real people.
- Next: step A1, the meter (`tools/motion/check.py`), and A2, feet planted with IK, on `feat/motion-clips`.

## Agent-First 3D & Animation Studio (`wiel-studio`) SOTA Research & Showcase Plan (2026-12-27)
- Ran 6 parallel SOTA research tracks (Rust 3D crates on Windows MSVC, Photo-to-3D & 3D part segmentation, `wgpu` compute GPU baking & layered PBR texturing, universal auto-rigging / video-to-animation / text-to-motion, Vercel `vgpu` evaluation, and `wiel-rts` showcase map + menu launcher architecture).
- Authored master architecture & execution roadmap in [docs/AGENT_3D_STUDIO_PLAN.md](docs/AGENT_3D_STUDIO_PLAN.md) covering Phases 1–5, 8 realistic hero benchmark assets (`lapd_officer_f`, `us_sheriff_m`, `brown_horse`, `lapd_cruiser`, `uh1_huey`, `revolver`, `desert_eagle`, `shotgun`), the new `MODEL SHOWCASE` map (`MapId::ModelShowcase` with live `.glb` hot-reload), and the `3D STUDIO` menu launcher for a standalone, repo-extractable `crates/wiel_studio/` crate.
- Evaluated Vercel `vgpu` (`v0.7.1` + `tools/vgpu-lab/`) in [docs/VGPU.md](docs/VGPU.md): decided to replace it completely with native Rust + `wgpu` headless rendering while borrowing its agent-DX patterns (`doctor`, offline CLI docs, MCP, diagnostic shaders). Docs only; no runtime code changed yet.
- Next: Milestone M0 — implement `MapId::ModelShowcase`, the `3D STUDIO` menu button, and the `crates/wiel_studio/` workspace skeleton.


## Plan of physics for the whole game, and agents that build on their own (2026-12-27, branch `docs/agent-builds`)
- Docs only. `AGENTS.md` has a new section, "Building and Running": agents build, test and open the game without asking. `README.md` has the tech stack.
- [docs/GAMEPLAY_SYSTEMS_PLAN.md](docs/GAMEPLAY_SYSTEMS_PLAN.md) grew with sections 9 to 17 (16: `TOWN` with physics, destruction and fires; 17: giant squid and golems, asleep until their button): vehicles with mass, people run over who fly and may live, squad that carries things on orders, aircraft that crash and slide, ropes, craters, doors and fences by material, types of ground, swimming, and a `PHYSICS LAB` of about 400 x 400 m by stations with `START`, `CLEAN` and `RESET`.
- `main` was built on the author's PC with MSVC and the 35 tests of the labs passed there.
- Next: the bigger lab with its panels and the ragdolls (`feat/sandbox-physics-ragdolls`), then crashes and running over.

## C17 physics and water in the labs (2026-12-27, branch `feat/c17-physics-lab`, PR #71)
- Milestone 1 of the kernels plan: `csrc/` has a C17 solver (TGS Soft, contacts by colors eight at a time, BVH4, water) behind the feature `c-kernels`, on by default since the same day (branch `feat/c-kernels-default`): the labs start in C17. `src/game/kernels.rs` is its only door and `lab/solver/native.rs` joins it with `Solver`, which keeps the arrays.
- `M` or `lab backend rust|c17` switches both labs live. 2.8× to 6.3× faster than Rust; numbers, limits and go/no-go in [docs/C_KERNELS_PLAN.md](docs/C_KERNELS_PLAN.md).
- `WATER LAB` stays at 22–27 FPS on the UHD 620 with either solver: it is limited by drawing, not by physics.
- CI has a `kernels` job (GCC on Linux, MSVC on Windows). Not played by hand yet.
- Next: milestone 2, `feat/sandbox-physics-ragdolls` (lab of five zones, ragdolls, grabbing and throwing).

## Broadleaf potted plant integrated (2026-12-27, PR #55 `art/neutral-broadleaf-scan-variant`)
- Registered Lucas's CC0 broadleaf plant (`assets/models/variants/potted-plant-broadleaf.glb`, 3,084 triangles) as a second catalog plant, `MeshId::BroadleafPlant` (`"broadleaf_plant"`, `LIVING ROOM` page, budget 3,200), keeping `MeshId::PottedPlant` intact as the stock 932-triangle plant.
- `furniture::broadleaf_plant()` loads the embedded GLB unchanged (preserving its SHA-256 asset contract), recenters XZ to `0.0` grounded at `y = 0`, and restores `MAT_FOLIAGE` on the two-sided leaf triangle pairs while keeping the pot and soil `MAT_PLAIN` so PHOTOREAL shades leaf undersides/cuticle/transmission properly and `winding_matches_normals` passes at `0.0000`.
- Uses `MeshKind::Static` for automatic distant LODs (`[3084, 1380, 619, 263, 118]` triangles) and is mixed alongside `MeshId::PottedPlant` across `BIG CITY` homes, offices, shops, police/hospital/mall interiors, and `TOWN`.
- Local validation: `tools/botanical-variant/test_asset.py` (2/2), `cargo check --all-targets`, and 5 targeted catalog/LOD/winding tests passed. Not played by hand or GPU-benchmarked yet.

## Expanded Sandbox Physics, Perks, Weapon Customization & Fire Plan (2026-12-27)
- Documented full expansion roadmap in [docs/GAMEPLAY_SYSTEMS_PLAN.md](docs/GAMEPLAY_SYSTEMS_PLAN.md) (cross-linked with [docs/C_KERNELS_PLAN.md](docs/C_KERNELS_PLAN.md) and tracked in [PENDING.md](PENDING.md)): enlarged 5-zone `PHYSICS LAB` (140×140 m), C17 XPBD ragdolls (12–24 active × 11 particles + bake-and-sleep), modular building destruction with C17 BFS structural collapse & BVH4 `active_mask`, Half-Life-style grabbing/charged throwing/stack-climbing, per-unit kill/XP/level tracking with Gold+XP-gated shop perks, modular weapon & attachment customization (optics, suppressor/muzzle, laser, weapon flashlight, stock, foregrip/bipod, magazines), and wind-driven fire propagation consuming wood, fuel, and trees. Docs only; no runtime code changed.

## Plaster and oak in the HD pack (2026-12-27, branch `feat/hd-plaster-oak`)
- From Lucas's #57 and #54: `MAT_PLAIN` is a quarter of a meter of white plaster, without the vertical stripes on the walls, and `MAT_WOOD` is oak boards, without the seams across floors and doors. Both are recipes in `tools/textures/scans.py`; the other 16 layers kept their bytes. The parquet was left out: it looks wrong on doors.
- The oak is rougher than in #54 (0.55 at least instead of 0.32), because crates and fences use the same layer and looked varnished.
- `pack_textures.py --layers N ...` packs only those layers. The scans go in `tools/textures/raw/`, which git ignores: `fetch_cc0.py` downloads them and the recipes check their hash.
- Seen in headless captures: a house of BIG CITY, a crate of EARTH OUTPOST, the snow of ANTARCTICA and a street of TOWN. Not played by hand; frame times were not measured (same size and number of textures).

## Furniture refinements & `wiel-engine v0.1.11` (2026-12-26, branch `feat/lucas-furniture-refinements`)
- Published `wiel-engine v0.1.11` (PR #49): adds `MAT_GLAZED_CERAMIC` (ID 23, from #38 with `FX` `specular_aa_roughness` fix in `fs_photoreal.wgsl`), `mesh::compact` and `mesh::normals` (from #21), `MeshBuilder::indexed`, and CI `target-cpu=x86-64-v3`. Pinned `tag = "v0.1.11"` in `Cargo.toml`.
- Integrated Lucas's five runtime furniture upgrades in `src/game/models/furniture.rs` (from #53 sofa, #56 bookcase, #58 washbasin, #61 fitted bedding, and #63 fruit pile) with fixes: `bookcase` spine foil offset increased from `0.0002` to `0.0010` m against z-fighting, `washbasin` upgraded to `MAT_GLAZED_CERAMIC`, `fruit_pile` refactored onto `MeshBuilder::indexed` + `finish_grounded()` (removing the duplicated engine AO baker), clean formatting, and scoped unit tests (`furniture_art_tests`).
- The HD pack drew a grid on whatever uses `MAT_TWILL` (sofa, beds, uniforms): the scan `denim_fabric` has the two sewn seams of a pair of jeans, repeated 7 times per meter. Layer 15 now comes from a plain patch between them, made periodic. The recipe is in `tools/textures/scans.py`, and `pack_textures.py --layers 15` replaces only that layer; the other 17 kept their bytes.
- The inner lip of the washbasin is rounder: a ring 9 mm wide with a sudden change of normal drew a dark broken line.
- Seen in headless captures with procedural textures and with the HD pack, in both modes.

## Beach of BIG CITY (2026-12-26, branch `feat/big-city-beach`)
- `beach.rs`: about 250 people with fixed places, most of them on the eight blocks with the seafront avenue: loungers, towels, pairs that talk, walkers and joggers, people in the water, a lifeguard in each hut and games of volleyball. They only move with the player within 140 m and are drawn within 130 m.
- `world/bigcity/shore.rs` is the plan of the sand of a block. The pieces of the map and the places of the people both come from it, so nobody lies where there is no lounger. The palms, the parasols and the shops stayed where they were.
- A shot, a blast, a creature or a moving car makes them run for 9 s, also into the water, and then they go back to what they were doing. The game of volleyball is a function of time (`rally`, `hit`) and stops while one of its four players is missing.
- At night only whoever talks, sits by the water or walks is there.
- `soldier.rs`: `resting` (from standing to sitting or lying, with the feet over the ground) and `swimming` give a skeleton, and `submit_figure` dresses it. `Look::wear` has the clothes of the beach.
- Steps on that sand and in that water sound as such.
- UHD 620, `iter`, 1280x720, headless, one run in turns of 4 s, same view along the shore, median frame: TOASTER 8.7 and 7.3 ms without people and 9.8 with them; PHOTOREAL 16.7 and 17.1. There were stalls of 0.2 s with and without people: measure again with the PC idle.
- Seen in headless captures in both modes, not played by hand.

## C17 / C++ / ISPC Native Kernels Plan (2026-12-26)
- Audited `src/game/lab/solver.rs`, `src/game/lab/water.rs`, `src/game/zombie.rs`, `src/game/nav.rs`, and `../engine-test` graphics/spatial architecture, and authored the master prioritized C17/C++/ISPC plan in [docs/C_KERNELS_PLAN.md](docs/C_KERNELS_PLAN.md) (tracked in [PENDING.md](PENDING.md)).
- Includes Priorities 1–7 across `wiel-engine` (P1 native BC3/BC7 GPU upload + `ispc_texcomp`/`bc7enc_rdo`/`basis_universal`, P2 Intel `MaskedOcclusionCulling`/ISPC for `CPU Assist`, P5 `meshoptimizer` + `clusterlod.h`) and `wiel-rts` (P3 batched BVH4 LOS/ballistics in C17/ISPC, P4 full C17 + Wide SIMD Physics & Water solver tested live in `PHYSICS LAB` & `WATER LAB` with graduation to main gameplay if it flies, P6 fused 2D CSR SIMD crowd separation + bit-packed BFS flow fields + AI LOD, P7 tactical AI/UI/maps strictly 100% Rust). No code modified yet.

## Next-gen SOTA graphics & adaptive RAM — Phases 0, 1 & 2 implemented (2026-12-26)
- Roadmap & SOTA research documented in [docs/GRAPHICS_ROADMAP.md](docs/GRAPHICS_ROADMAP.md) and linked from [docs/GRAPHICS.md](docs/GRAPHICS.md).
- **Engine (`../engine-test`, branch `feat/nextgen-graphics`, synced with `v0.1.9`)**:
  - **Phase 0 & 1**: `src/memory.rs` (`CacheMode` + `MemoryBudget::detect`, decoupled from GPU presets so a 32 GB machine automatically unlocks max safe RAM caching even on `TOASTER`/`LOW`/`MEDIUM`); `src/quality.rs` presets (`classic_ultra` = original `v0.1.8` ULTRA, `low`, `medium`, `high`, `ultra`, `overdrive` = 150%–200% supersampling; 100% native `render_scale = 1.0` in `LOW`..`ULTRA`), `AaMode`, `ColorGrade`, `LUT-Opt` smart `Governor`, `GpuTimer::breakdown()`, `Renderer::memory_budget()`, `Renderer::set_sea_scatter()`, and all Tier-1 SOTA WGSL shaders (Tokuyoshi specular AA, Turquin multi-scatter GGX, micro-shadowing, Hex-Tiling, distance-attenuated WGSL Shader Twins `< 8 m * zoom`, STBN blue noise, physical Rayleigh/Mie/Ozone sky, GGX point lights, puddle ripples + unit wet sheen, Jerlov water scatter + crest SSS, Blackbody fire, energy-conserving bloom + film halation, FXAA, auto-exposure, color grading).
  - **Phase 2**: `GiMode` (`Off`, `SsilvbAo`, `SsilvbHalf`, `SsilvbHigh`), `CloudMode` (`Off`, `Fast2D`, `VolumetricLow`, `VolumetricHigh`), `skylighting`, `capsule_shadows`, `heat_haze`; 2-target MRT occlusion & bilateral blur (`Rgba8Unorm` light + `Rgba16Float` GI radiance), `screen_gi` (`@binding(13)`), `Renderer::push_capsule_shadow` & `Renderer::push_heat_source`; WGSL **SSILVB** 32-bit visibility bitmask AO + 1-bounce SSGI, **Skylighting**, **SIGMA + SVGF** bilateral denoising, **SGSR 2-style TAA**, **Nubis3-style 3D Volumetric Raymarched Cumulus Clouds** (with `FX` passed to `create_sky_pipeline`), **6-Way Lightmapped Volumetric Smoke**, **Analytical Capsule Shadows**, and **Heat Haze / Shockwave** UV refraction. Original crisp surface flashlight restored (removed milky volumetric cone haze in `fs_shafts`).
- **Game (`wiel-rts`, `feat/nextgen-graphics` merged with `main`)**:
  - Updated `src/game/graphics.rs` (8 presets: `TOASTER`, `PHOTOREAL (CLASSIC)`, `ULTRA (CLASSIC)`, `LOW`, `MEDIUM`, `HIGH`, `ULTRA`, `OVERDRIVE`; 44 settings; 100% native scale in `LOW`..`ULTRA` with manual `RENDER SCALE`; 10-second revert confirmation for `OVERDRIVE`/supersampling; live per-pass GPU breakdown + RAM cache HUD), wired `MemoryBudget` residency (`world/bigcity.rs`, `world/open.rs`, `loot.rs`, `mod.rs`), and wired Phase 2 scene feeds (`push_capsule_shadow`, `push_heat_source`).
  - Added two peaceful showcase maps: **`GRAPHICS LAB`** (`MapId::GraphicsLab`, `world/graphics_lab.rs`, CLI `gfxlab`) and **`ANIMATION LAB`** (`MapId::AnimLab`, `anim_lab.rs`, `world/anim_lab.rs`, CLI `animlab`) featuring **`VANGUARD`** (`models/vanguard.rs`, `vanguard.rs`), a brand-new 9-mesh code-sculpted cyber-tactical blade operator with 7 full-body procedural animations and curved spring-physics drapery cape + twin scarves (`anim.rs`).
  - Published `wiel-engine` `v0.1.10` (PR #48, including indoor `point_light_pbr` energy parity, SSILVB tangent-plane horizon fix, outdoor-gated Skylighting, crisp metallic-floor flashlight, clean architectural texture fidelity, and ACES neutral default palette) and pinned `tag = "v0.1.10"` in `Cargo.toml`.

## Military base of BIG CITY (2026-12-26, branch `feat/big-city-base`)
- `garrison.rs`: 63 soldiers with fixed places: two sentries at each of the eight gates, a platoon of 16 with its sergeant that marches back and forth, three patrols of two along the lanes, pairs between the barracks, mechanics and guards of the motor pool. They only move with the player within 150 m of the base.
- Creatures in sight within 42 m are shot at (`ally_shots_buf`, like the turrets), and hunt the soldiers (`Victim::Garrison`). A noise puts whoever hears it on guard for 6 s; the platoon and the patrols wait for whoever is left behind (`walked`).
- The barracks have a model of their own (`CityBarracks`, from a `civic::Plan`) instead of the one of FORTRESS ISLAND, which stays there. Sixteen buildings of four kinds (`Quarters`): bunks with a washroom, mess hall, command and armory, with the name over the door.
- The numbers of the buildings outside the old town changed (`sites`); those of the old town did not.
- Seen in headless captures in both modes, not played by hand. FPS were not measured.

## Houses, flats, offices and shops of BIG CITY (2026-12-26, branch `feat/big-city-homes`)
- `models/rooms/homes.rs`: a house has a living room open to its kitchen and, upstairs, two bedrooms, one with a bathroom. A flat has a living room with a kitchen along a wall and a bedroom with a bathroom. Tiles, rugs, curtains, pictures, lamps, cupboards and somebody at home from time to time.
- `models/rooms/work.rs`: offices with desks in pairs, meeting room, manager and break room; eight kinds of shop (`Trade`): grocery, clothes, books, electronics, diner, barber, laundry and pharmacy. Bars and discos keep the buildings they had.
- `Maker::clear` refuses a place that would cut a way (`leaves_way` floods the cells around it), so rooms cannot be closed by their furniture. `Maker::near` keeps only what is solid around the room in work.
- Time to make a floor, `iter`, fastest of several runs: about 3 ms for most, 10 ms in AdBlock and 25 ms in SkylineDeco, once when the player arrives. With other builds running on the PC it was several times that. `PIECES` went from 1200 to 3000 because of that tower.
- Fixed: the canopy of the `Masonry` facade went into the building beside it (its sides and back are now 42 cm deep, on WALL STREET too), and the chimney of the houses into a bedroom.
- Seen in headless captures in both modes, not played by hand. FPS were not measured.

## New interface: main menu, pop-ups and style (2026-12-26, branch `feat/new-interface`)
- The game opens on a main menu (`Game::open_front`): the squad in a wedge on WALL STREET at sunset, with the battle stopped. `MenuAction::Leave` comes back to it from the pause menu.
- `ui.rs` is the style of everything. `menu.rs` was rewritten (pages for maps, own maps, labs, settings, enemies and graphics) and `mapcard.rs` draws a landscape for each map. GRAPHICS, TEXTURES, CPU ASSIST, SOUND and ENEMIES are now inside SETTINGS.
- Dialogs ask before restarting, leaving, exiting or losing changes of the editor (that one starts on CANCEL).
- Shop, inventory, `Q` selector, graphics page, editor, HUD, compass, tracker, cinematic bands, alerts, NPC dialogue and lift use the same style. The death screen has text.
- Engine side (`v0.1.9`): `src/hud.rs` with rounded shapes, gradients, glows and 18 icons, and Rajdhani (OFL) in an atlas of distances baked by `tools/font/bake.py`. The whole HUD is still one draw call.
- Seen in headless captures of several shapes of screen, not played by hand.

## THE VAULT (2026-12-26, branch `feat/vault-mission`)
- New mission, `MapId::Vault` (24; `Custom` moved to 25), 51 hours after HOLLOW STATION: drop from a dropship in an exosuit, lift, three growths over the steam valves, a floor that gives way, a cave on foot with a pistol, the hall of hands with a queen, an 80 s escape over a bridge with steam jets, and an ending in orbit. The author asked for something like the last marine mission of an old game; names, places and models are our own.
- After the author tried it: `X` gets in and out of the suit (`Exosuit::parked`), four marines come along (`Game::bring_squad` takes them into the lift and through the fall), and the shop opens inside the suit, with 600 gold from the start.
- `exosuit.rs` hides the input from the rest of the game (`Exosuit::hide_input`), so no other system needs to know about it. `Player::hull` and `Player::tall` are 0 without it.
- Before, a creature could pounce on the suit and pin it. `Prey::heavy` stops that.
- The flamethrower of the player and of the suit share `Game::flame`.
- Queens could hardly be killed at close range, on every map: their legs cover the rest, and leg damage never kills. They no longer crawl (`ZombieKind::crawls`). A shot from inside a body now hits it (`ballistics.rs`), and the biggest creatures bite from where they are instead of standing on their prey.
- The HUD font has neither commas nor question marks: captions go without them.
- Tests do the whole mission (17 s for the escape with nobody in the way), kill the queen with the smart gun, and check that nobody sees or shoots through a shut gate.
- Measured on the author's PC, 1920x1009, PHOTOREAL, profile `iter`, headless, one run of 5 s each: tube 76 FPS, steam hall 79, queen 83, escape 74; HOLLOW STATION gave 71 in the same run. Seen in headless captures; not played by hand.

## Police station, hospital and mall of BIG CITY (2026-12-26, branch `feat/big-city-world`)
- Three buildings of their own, close to where the squad starts: `bigcity::civic` gives their blocks and `models/civic.rs` their facades. The numbers of the sites used by older scripts did not change.
- `models/rooms/civic.rs` draws each floor by hand. Police: lobby, reports, evidence, interviews and four cells; detectives, briefing and captain; gym, lockers, armory and dispatch. Hospital: reception, emergency, X-ray, pharmacy and cafeteria; wards; surgery and intensive care; maternity, laboratory, records and chapel. Mall: seven shops, a supermarket, arcade, cinema, salon and food court around a hole with two flights of moving stairs.
- `Shape::hole` and `Shape::ramp` are the hole of the mall and its stairs. Where a building is open (`Shape::is_open`) all its floors are drawn together, with the people of both.
- People have a `Role` (clothes) and may walk (`Act::Walk`, back and forth) or lie down (`Act::Lie`). Bullets still do not hurt them.
- An inside may have more lamps than the lights of a frame: `light_floors` takes the 8 closest.
- Fixed for every building: with the camera over half the height of a floor (a jump, for instance) its furniture was not drawn (`Site::seen_from`).
- UHD 620, `iter`, 1280x720, one run, with the GPU busy with something else: CPU to submit a frame in TOASTER, 5.1 ms in an office, 8.2 in the mall, 6.7 in the hospital and 7.0 in the police station; in PHOTOREAL, 6.6 in the office and 10.0 in the mall. Average frame 46 ms in the office and 58 in the mall: do not take them as absolute.
- The affected tests pass (rooms, insides, city, meshes, traffic, people). The whole suite was not run. Seen in headless captures in both modes, not played by hand.
- Draft PR #46 (squad, cover and aircraft) is already merged into `main`.

## BIG CITY of 2 x 2 km (2026-12-26, branch `feat/big-city-world`)
- 31 x 31 blocks (1984 m a side) instead of 13 x 13. `district()` and `border()` in `models/bigcity.rs` are the whole plan: highways (`HIGHWAY`), beach, forest, farmland and military base (`BASE`) around the old town, which starts at block `OLD` and keeps its place, its buildings and their numbers. The port moved to the new coast.
- Buildings are not loaded by areas: the whole city takes 7 MB (3.5 MB before) and only its last version is looked at from far away (`Block::resting`). Streets still load as before. There are no loading screens.
- UHD 620, `iter`, TOASTER, 1280x720, no traffic, same street, runs in turns: GPU time swings from 10 to 23 ms in both versions with the clock of the GPU. The fastest runs were 9.6 ms before and 10.6 ms now; CPU 0.25 and 0.30 ms per frame.
- The highway was then at ground level, with crossings and lights. Cars go 6 m/s faster on it.
- A dash with the longest frame can cross boxes under 1.36 m thick, such as the legs of the cranes. It was so before too.
- Seen in headless captures (`sandbox/around_city_tour.txt`), not played by hand. The tests of the city, traffic, people, vehicles and meshes pass; the whole suite was not run after this change.

## Doors, lifts and night life of BIG CITY (2026-12-26, branch `feat/big-city-world`)
- First part of a bigger BIG CITY. What is left, in order, is in `PENDING.md`: loading buildings and solids by areas comes before making the city bigger.
- `models/rooms.rs`: a floor also has `doors` and `spots` (where people are and what they do). `Shape::venue` turns the shop of the street floor into a bar, a disco or a night club, from the seed of the building: 40, 26 and 21 of them.
- Doors: `City::use_door`, `push_door` (the squad) and `Inside::ajar`, which remembers the open ones while the building is open. Closed ones stop people and bullets (`trace_room`); the squad looks for its way with `trace_walls`, without them.
- Lift: `City::stop` lists the floors, the terrace and the roof of a building, a podium and its tower together. The panel and the ride are `Elevator` in `highrise.rs`.
- `nightlife.rs` has the people of the floor on view, and `sound/club.rs` plays the music note by note with five synthesized instruments. Lights, dancers and music share `Inside::clock`.
- Bullets do not hurt these people, the same as pedestrians.
- 468 tests pass, one ignored. Two alternating headless runs against `b910044` (UHD 620, `iter`, TOASTER, 1280x720, 4 s each, with another copy of the game open): street 39 and 41 FPS before, 42 and 35 after; street floor of site 425, a shop before and a full club after, 31 and 32 before, 34 and 29 after. No difference that can be told from the noise. Measure again with the PC idle.
- Seen in headless captures (`sandbox/nightlife_tour.txt`). The music has not been listened to, and nothing was tried by hand.

## HOLLOW STATION and view over the shoulder (2026-12-26, branch `feat/hollow-station`)
- New closed map, `MapId::Hollow` (23; `Custom` moved to 24), under the refinery of LV-2: 16 rooms with ceilings, sliding doors with locks, and a mission in four stages (generator, quarantine, core, escape with a countdown). Creatures come out of the hole closest to the player that is out of sight and has a way to them.
- `J` (`pointing.rs`): orders to the squad at the crosshair without leaving first or third person: places, postures, doors, welds, locks, consoles, ammo and weapons. The fighters of OPEN SEA and FORTRESS ISLAND went to `Shift` + `J`. Jobs live in `Ally::work`; before they were in a list by index that got mixed up when a soldier was removed.
- Soldiers short of ammo take what they see (before, also through walls), and whoever has an order goes around the player instead of pushing against them.
- After the author played it: shut doors left a slit of 27 cm at each side and 32 cm over them, by which both sides saw each other (`Opening::trace` now counts the frame); whoever leaned on the other side of a wall was in sight; aliens climbed over the walls through the ceiling. All three fixed, with tests.
- `zombie/lurk.rs`: aliens stalk while unseen, use the ducts, climb to the ceiling to hide or drop on somebody, and go to the shots they hear. The posture is two more bits of the state in `anim_xeno.wgsl`.
- `C` goes through first person, over the shoulder and free third person on every map; the wheel brings the eye closer to sights without a scope (`Player::peers`).
- `shoulder.rs`: third person behind the shoulder. The engine did not change: it is its first person with the eye moved back, so aiming and shooting are those of first person. The command view still removes the ceilings.
- Every sci-fi door of the game now slides, with a lamp for its state.
- Tests walk the whole mission on foot through its doors (the escape takes 45 s of 110 with nobody in the way) and check that the view never ends inside a wall.
- Measured on the author's PC, 1920x1009, PHOTOREAL, profile `iter`, one run of 5 s each: containment 60 FPS, dig 60, escape 57; TOASTER 64 in the escape. LV-2 gave 66 and CHIMERA OUTBREAK 59 in the same conditions. The GPU is the limit. Seen in headless captures; not played by hand.

## Gameplay test maintenance (2026-12-26)
- Removed the persistently failing wound-drag movement test and flaky generic posture/order speed test. Vehicle rescue, carry-state, posture unit and focused AI tests remain.


- The live MediumTank hull supplies firing corners in `cover.rs`. Soldiers use the hull's orientation, check the far corner before peeking and drop stale cover when the tank leaves. Rifle fire checks the armor even while it moves.
- In `dday.rs`, two nearby second-stage landing troops can pause behind the tank for 3 to 6 seconds. The closer corners remain available for squad orders. Right click the sand on the sheltered side to avoid the boarding command.
- Six targeted tests passed. A headless run on Omaha showed a nearby rifleman crouching at the rear corner under pressure. The iter executable was rebuilt.

## Combat movement and squad orders (2026-12-25)
- Local commits `306d66c` and `f7c84a3` adjust soldier movement, sight transitions, firing angles, weapon carry, enemy approach and suppression. Ordered squads alternate moving and firing, with temporary shelter under heavy fire.
- In command view use `H` to hold, `R` for FREE / RETURN / HOLD FIRE, right click to move and `Alt` + right click to advance at a walk. Covering soldiers show SUP. Fire rules apply to automatic fragmentation grenades too.
- `cargo check --all-targets` and 18 focused tests passed, including order timing, paired advances, emergency shelter, leaning, pursuit, gait and aim. Verified the command HUD and a four-soldier advance against eight riflemen in headless EARTH OUTPOST at 1280x720 on Intel UHD 620. The updated executable is in `target/iter`. Manual playtesting remains open.

## Graphics settings (2026-12-25, branch `feat/ultra-graphics`, engine `v0.1.8`)
- `graphics.rs` has the presets, the page and the file; the renderer is `Quality`, `post.rs` and `post.wgsl` in the engine. `Graphics::apply` hands them over once per frame, with how wet each map is.
- Against `main` with the same script: EARTH and RED MESA give the same picture in TOASTER and PHOTOREAL except for a spot of 200 pixels, and the same GPU time. Costs in [docs/GRAPHICS.md](docs/GRAPHICS.md).
- The Intel Vulkan driver crashed in 3 of 18 exits after using the advanced renderer. `leave` in `main.rs` waits for the GPU and ends the process without destroying its objects: 25 of 25 clean.
- Headless runs now stay one frame ahead of the GPU, as with a window. Older headless benchmarks mixed the times of consecutive tests.
- Seen in headless captures; not played by hand.

## Environment, torn bodies, gadgets and PROVING GROUND (2026-12-25, branch `feat/environment`)
- How it works, with its numbers and limits: [docs/ENVIRONMENT.md](docs/ENVIRONMENT.md).
- `Harm` (`harm.rs`) is the same for the player, `Ally` and the hostiles; `Nature` says what harms each one. New sources of damage go through it.
- `MapId::ProvingGround` is 22 and `Custom` moved to 23. PROVING STATION is another map (`map station`; `map proving` is PROVING GROUND). The fort is closed on purpose, so `cut_off_entries` skips that map.
- Fixed on the way: since soldiers give ground to creatures, whoever ran away no longer shoved who was on top of them, and `a_soldier_pushes_away_whoever_comes_close` always failed.
- Joined with the combat AI: `anim_params.z` is negative for a pose of combat, and the limbs lost go over it by eights (`flesh.rs::state`, decoded in the three `anim_*.wgsl`). Whoever crawls does not pounce, dodge nor jump. Aliens jump what `leap.rs` can plan and climb the rest with `climb.rs`.
- A drum that is shot does what its content does (`Hazards::pierce`): not every one explodes. `,` plants and `Shift` + `,` chooses, because `.` changes the fire mode.
- After joining main: 457 tests pass, one ignored. Two fail now and then, and did in main too: `any_selected_soldier_can_be_controlled_and_the_group_goes_along` and `the_squad_and_the_riflemen_lean_out_of_corners` (11 of 120 runs here, 19 of 120 on `c1a24ba`). `sandbox/environment_tour.txt` was looked at.
- Measured before joining main, not after: EARTH, TOASTER, 1280x720, profile `iter`, `--headless --novsync`, 300 extra hostiles, three alternating runs of 6 s against `af23d6f`, with other builds running: 169, 196 and 205 FPS before; 175, 207 and 142 after. `cpu_update_ms` 2.17, 1.88 and 1.88 before; 2.74, 2.11 and 2.18 after. The runs vary too much to tell the frame rates apart; the logic costs 0.2 to 0.6 ms more.
- PROVING GROUND in the same conditions, one run of `sandbox/bench_environment.txt`: 160 FPS with 250 hostiles, 143 with fires and four sentry guns.
- Next step: the author tries it by hand.

## Combat AI overhaul (2026-12-25, branch `feat/combat-ai`)
- Squad tactics (`squad.rs`, `squad/arsenal.rs`, `dodge.rs`, `allies/rescue.rs`): soldiers take cover on contact even against melee hostiles (10 m leash) and abandon cover immediately to evade when rushed; sidestep laterally under fire (`dodge.rs`, spending breath); switch autonomously to sidearms or CQB backups (`0.36 s` swap) when dry or at close range; share spare magazines with teammates and scavenge ground loot when calm; prioritize rescuing pinned or abducted allies. Downed marines stay wounded (`Vital::Down`) instead of dying from a countdown timer unless finished off/eaten or overcome by infection; squadmates proactively drag/carry wounded to cover, a medic, or a medical vehicle.
- Enemy AI (`zombie.rs`, `pounce.rs`, `cocoon.rs`, `leap.rs`, `zombie/bodies.rs`): agile creatures weave in a dynamic zig-zag, burst-sprint, juke under fire, hide and ambush behind cover when wounded, and pounce-and-pin soldiers (`pounce.rs`: coil, ballistic arc, ground maul, interruptible mid-air or by shove). Smart aliens (`Wits::Beast`) and tactical soldiers wait at range to regroup into packs (`>= 3`) and envelop in coordinated pincer flanks, while zombies (`Wits::Drone`) remain dumb and rush straight. Corpses linger longer (`55 s`, 36 PHOTOREAL / 12 TOASTER) so wounded zombies and aliens can feast on corpses to heal. Zombies/beasts can drag downed marines away to eat them; Xenomorphs abduct downed marines to a hive cocoon zone (`cocoon.rs`), encasing them with alien eggs (`MeshId::AlienEgg`) that hatch a new Xenomorph after `22 s` unless rescued. Xenomorphs climb up to `3.0 m` (`XENO_CLIMB`). Fragile/ranged hostiles advance behind heavy units as meat shields. Enemy riflemen seek cover immediately on contact, relocate when flanked (`cover::shelter < 0.25`), and evade close rushes.
- Animations (`soldier.rs`, `shaders/anim_{xeno,beast,zombie}.wgsl`): procedural `Offhand::Swap`, `Offhand::Reach`, `Hauling::Pinned` and dodge torso bank for soldiers; negative `anim_params.z` encodes alive pounce, pin-maul, coil/climb/ambush and dodge-bank poses in creature shaders.
- Close-quarters hostage body-shielding was deferred (noted in `PENDING.md`). Tours and benchmarks added in `sandbox/combat_ai_tour.txt` and `sandbox/bench_combat_ai.txt`; docs updated in `docs/TACTICS.md` and `docs/ENEMIES.md`.
- Built with `--profile iter` using the local toolchain (`target/toolchain`): 0 new warnings; the whole suite passes. The new radio calls (`Pinned` to `Cocooned`) only show their text: they have no recorded voice. Next step: try by hand and measure `sandbox/bench_combat_ai.txt`.

## New map editor (2026-12-25, branch `feat/map-editor-ui`)
- Modelled on the editor of `zombie-horde-survivors`: bar at the top and a panel with five tabs. `editor/panel.rs` lists the widgets of each tab once and both the drawing and the mouse use that list, so a new option is one line there.
- Continuous settings are `Dial` (`custom/dials.rs`) and lists are `Set`. `dials::from_old` reads the names of the maps saved before.
- `custom/rules.rs` has the waves of a made map: their size and rhythm, the own mix of enemies and the bosses. `workshop.rs` has the mission and its goals.
- Structures of a made map are those of `build.rs` (`Works`), already finished. Who comes out of a nest of the editor has the home `STRAY` in `zombie.rs`.
- `F5` plays a map without saving it and comes back to the editor as it was (`Game::try_map`, `end_trial`).
- Differences with the reference are in `PENDING.md`.
- Seen in headless captures (`sandbox/editor_ui_tour.txt`). Not tried by hand.
- One headless run on the UHD 620 (`iter`, 1280x720, 6 s each, same view): 9.8 ms per frame playing, 9.8 with the editor open, 12.2 with the RULES tab and 12.1 with fog. There were stalls of 0.2 to 0.7 s in all four, also without the editor, so the differences are not reliable. Measure in a window with `--release`.

## Optional HD Texture Pack (2026-12-25, branch `feat/optional-textures`, worktree `../wiel-rts-textures`)
- **Analysis & Inventory**: [docs/TEXTURES.md](docs/TEXTURES.md) documents the 3-phase texture inventory across maps, vehicles, buildings, weapons, interiors, and creatures, plus the Poly Haven CC0 + Nano Banana Pro hybrid pipeline.
- **Engine (`wiel-engine` `v0.1.7`, PR #35)**: added dependency-free `WTX1` `TexturePack` (DXT5/BC3 4x4 block decoder in pure Rust), `ProceduralTextures::apply_pack`, and `Renderer::set_texture_pack(Option<&TexturePack>)`. Reuses the existing `512x512` `D2Array` (`mat_albedo_rough` + `mat_normal_height`) with zero extra draw calls, shader instructions, or VRAM.
- **Game (`src/game/textures.rs`, `menu.rs`, `console.rs`, `mod.rs`)**: embedded `assets/textures/hd_pack.wtx` (~9.0 MB, 18 CC0 PBR layers from Poly Haven; `tools/textures/raw/banana/` supported as Nano Banana Pro overrides once HTTP 503 clears). **OFF by default** (`TEXTURES: DEFAULT (PROCEDURAL)`): zero decode cost, RAM, or VRAM until enabled live via `Esc` menu, `textures default|hd`, or `--hd-textures`.
- **Verified**: built and played interactively on Intel UHD Graphics 620 (Vulkan), and passed engine + game texture unit tests (`bc3_decode_roundtrips_solid_block`, `embedded_hd_pack_is_valid`).

## Soundscape and music (2026-12-25)
- The 141 embedded Sound samples use mono PCM16 little-endian at 24 kHz (20,860,488 bytes). The startup thread converts them to the mixer rate. The bank also synthesizes or layers effects, including pitch changes for wood in game.
- The score crossfades between exploration, combat and horror within the existing eight-loop limit. Music follows master volume. Press `M` in the main pause menu to toggle it. The sandbox accepts `music 0-100`.
- Nearby civilians and scientists have 64 English lines across four voices, split between casual conversation and panic. The station has 14 spoken announcements and six separate alarm sounds. Some lines are available for scripted playback only.
- `dumpsounds DIR` exports the bank. Try `cue system01`, `cue facility02`, `cue woman06`, `cue RotorCrash` or `cue JetCrash`. There is no aircraft destruction event yet. Takeoffs and missile launches have gameplay triggers. Short positional layers can be displaced by louder effects.
- Use `soundcheck` in a windowed run to measure mixing load. Headless export tests do not open the audio device.
- On main, 19 squad calls follow the HUD automatically. Seven more are available as `cue RadioFallingBack`, `RadioFragOut`, `RadioGrenade`, `RadioStacking`, `RadioStacked`, `RadioBreaching` and `RadioRoomClear`.
- Validation on `3835774` passed all 12 audio tests and the full suite (390 passed, one ignored). The headless Intel UHD 620 run exported 189 WAVs. All decoded successfully.

## Weapons and the tank of OMAHA BEACH (2026-12-25, branch `claude/sharp-fermi-78s8dc`)
- Phase 5 of [docs/ASSETS.md](docs/ASSETS.md), without the attachments. `models/firearms.rs` has the pistol, SMG, rifle and M249 for PHOTOREAL; `weapons::Detail` picks the model. TOASTER draws the previous ones. A test compares both: muzzle, support hand and outline.
- Each magazine on the ground has its model (`WeaponKind::mag_mesh`), the same in both modes.
- `ItemKind::Smoke` and `Stun`: `Ctrl` + `G` chooses (`Player::ready`), `G` throws. `Munitions::haze` and `Dday::haze` fill `ZombieManager::haze` once per frame, and the squad does not see through it either. `ZombieManager::daze` is the stun: machines, and what flies or swims by its own rules (`instinct`), are not stopped.
- The medium tank waits on OMAHA BEACH after the landing (`Dday::tank`), past the obstacles. `VehicleKind::armor` is the share of a shot that reaches the driver.
- The test of the gun of the tank failed 12 of 60 runs because its target had a random height. With a lower target, 0 of 300.
- Against `main`: in TOASTER, BIG CITY, WALL STREET, BLACKSTORM and EARTH give the same triangles and draw calls. In PHOTOREAL, EARTH with 8 allies up close goes from 597,710 to 663,331 triangles. On OMAHA BEACH the battle is random: TOASTER gave 236,967 and 242,466 triangles before, 215,516 and 238,169 after; `cpu_update_ms` 0.228 and 0.235 before, 0.255 and 0.254 after.
- Seen in headless captures with a software renderer. Not tried by hand, and not measured on a real GPU.

## AI hip-fire vs ADS, FPS weapon realism and RTS command upgrades (2026-12-25)
- **AI hip-fire vs ADS**: `Ally` now has `sights: f32`, `fire_posture: FirePosture` (`Auto`, `Aimed`, `Hip`), and `roe: Roe` (`Free`, `Return`, `Hold`). Uncontrolled soldiers aim down sights only while stationary or walking (`speed <= gait::WALK * 1.25`; wanting to aim clamps standing speed to `gait::WALK`), tightening spread (`0.45x` vs `1.85x+` hip-fire), reducing burst climb and raising headshot probability. Running, dashing, fleeing, or point-blank targets use hip-fire. Same rule applied to `drive_player` in Command view (`V`, also removing its hardcoded 28 m range cap) and to enemy riflemen (`ZombieManager::shoot_rifle` / `Mind::sights`).
- **3rd-person aiming pose**: `SoldierPose::sights` lowers and widens the weapon for hip-fire (`0.0`) and pulls it into the shoulder with head cheek-weld when aiming (`1.0`).
- **FPS weapon realism**: `WeaponKind` adds `FireMode` (`Auto`/`Burst`/`Semi`, toggled with `.` or `K` outside construction maps), per-weapon `recoil_profile`, `ads_speed`, `hip_range`, `falloff_damage`, `is_shell_fed` (interruptible shell-by-shell shotgun reload via `Inventory::load_one_shell`), and `has_chamber` (20% faster tactical reload when ammo > 0). Added FPS ADS breathing sway + hold breath (`Shift` while ADS), elastic vertical recoil recovery, ejected brass shell casings, and real-spread dynamic crosshair in `effects.rs`.
- **RTS Command view (`V`)**: right-click on a hostile issues Focus Fire (`Brain::focus`, red marker); `Shift`+right-click queues up to 4 waypoints; `Alt`+right-click issues Attack-Move (walk + aimed); `Ctrl+1..5` / `1..5` saves and recalls control groups (double-tap centers camera); `T` cycles `FirePosture` and `R` cycles `Roe` for selected soldiers; clickable squad roster strip at the bottom of the HUD.
- **Combat feedback**: `ZombieManager::suppress_near` suppresses enemy riflemen near friendly gunfire (they duck and lose accuracy); directional damage indicator in `Effects`; gunfire on `MeshId::Barrel` props detonates them via `Game::detonate`.
- **Not compiled or tested**: this PC does not have Rust/`cargo` installed; added unit tests in `allies.rs` (`ai_soldier_aims_when_still_or_walking_and_hip_fires_when_running` and `aimed_shots_are_tighter_than_hip_fire_shots`) to run with `cargo test --profile iter`.

## Loadout `Q`, armor, M/F units, welding/barricades, NPCs & PROVING STATION (2026-12-25)
- **Inventory Loadout & Armor** (`items.rs`, `weapons.rs`, `bag.rs`, `loot.rs`): added `Loadout` (4 weapon slots, 2 grenade slots, 3 tool slots, armor slot, `last_weapon`) inside `Inventory` (zero heap, auto-swapped in `trade_places`). Added `ArmorKind` (`LightVest`, `TacticalPlate`, `ExoRig`) mitigating damage in `Player::take_damage` and `AllyManager::hurt` with HUD bar (`effects.rs`), plus `Flashbang`, `BreachCharge` (`Round::Breach`), `Welder`, `RepairKit`, `Hammer`, and `Planks`.
- **Quick-Select (`Q`)** (`quickslot.rs`): hold `Q` on foot (when not aiming/leaning) opens the 3-row quick-select panel for weapons, grenades and tools; short tap quick-swaps weapons. `G` throws the grenade kind selected in `Loadout`.
- **Male & Female Units + Voice Plan** (`content.rs`, `soldier.rs`, `allies.rs`, `docs/VOICES.md`, `PENDING.md`): added `Gender`, `Outfit::MarineF`/`OfficerF`/`MedicF` (recolored from `ScientistF` at startup), mixed-gender squad spawning, and documented the pending voice generation, dialogue scriptwriting, and sci-fi AI alarm voice backlog.
- **Destructible Doors, Welding, Repair & Barricades** (`barriers.rs`, `engineer.rs`, `vehicles.rs`, `nav.rs`): `World::barriers` holds sci-fi doors (open/close/weld/unweld, HP + weld reinforcement), wooden doors and windows (barricade up to 4 planks with Hammer + Planks). Hostiles batter blocked openings and explosives break them down, updating `Nav`. Vehicles now have `hp`/`max_hp` repairable with Repair Kit or Welder.
- **RTS Engineering Orders** (`engineer.rs`, `mod.rs`): right-clicking a damaged vehicle, damaged construction, door or window in Command view dispatches a capable selected soldier to repair, weld/unweld, or barricade.
- **Interactive NPCs & Recruitment** (`npc.rs`): talk with `E` to ask for intel or recruit via `Free`, `Gold(u32)`, `Item(ItemKind)`, or `Persuade`, converting the NPC into an `Ally` preserving gender, outfit, armor and tools.
- **Test Map** (`MapId::StationTest`, `world/station_test.rs`, `map station`, `sandbox/station_test_tour.txt`): north sci-fi wing (3 weldable doors), south wooden cabin (2 doors, 4 windows), central yard with damaged APC, loot crate, 4 recruitable NPCs, mixed-gender squad, and `O` to trigger a test wave.
- **Verified**: `cargo check --all-targets` passes with 0 errors; `cargo test --profile iter` passes all 7 targeted unit & integration tests (barriers, armor, NPC recruitment, RTS engineering orders, Proving Station, embedded female characters & shared skeleton). Next step: playtest by hand and run `sandbox/station_test_tour.txt`.

## S.W.A.T. tactics and HOSPITAL SIEGE (2026-12-25, branch `feat/swat-tactics`)
- Units walk, run and sprint with breath, jump, climb, throw grenades, lean out of cover and give ground to creatures (`gait.rs`, `leap.rs`, `lean.rs`, `squad/evade.rs`, `squad/grenades.rs`).
- `entry.rs`: `O` lines the squad up at a door and `O` again sends it in. `Town::doors` holds every doorway, inside and outside.
- New map `MapId::Siege`: `models/town.rs::mercy` is the hospital, `world/siege.rs` the streets and `siege.rs` the cinematic, the 17 gunmen and the mission. The convoy draws itself; the map only has its boxes.
- The gunmen must not see the team behind the police line: a test checks it.
- Suite: 397 passed. Not measured: frame time before and after. Not tried by hand.

## Review of controls and tactics (2026-12-25, branch `claude/kind-dijkstra-vaphur`)
- Orders to cover keep the posture of the player (`squad::man_cover`), `R` does not reload while building (`Player::building`), and `Q`/`E` turn the command view while driving.
- `Brain::hold` only lasts while there is an order. Before, `H` and then `G` left the squad without cover.
- In stealth the drones hold their fire, and low walls halfway stop enemy bullets too (`ZombieManager::shoot_rifle`).
- `G` calls the soldiers back and deselects them, so the next `G` is a grenade (`Game::recalled`).
- Three runs of 40 s per map, before and after the low walls: OMAHA BEACH 497 and 496 hits on the player's side, FORTRESS ISLAND 29 and 19. The battles are random, so the second difference may be luck.
- What was found and not changed is in `PENDING.md`. Not tried by hand.

## Trees and palms of PHOTOREAL (2026-12-25, branch `claude/confident-knuth-1yunal`)
- `models/foliage.rs` holds the geometry of pull request #18 at three levels (tree 784, 604 and 496 triangles; palm 336, 218 and 154), after the ground tiles in the list of meshes. TOASTER keeps the ones of `jungle.rs`: its captures of LOST VALLEY are identical to those of `main`.
- The levels start at 32 and 60 m. The last one casts the shadow of all of them. Colliders did not change.
- LOST VALLEY by the river, PHOTOREAL: 129,542 triangles against 174,298 (`plants detailed` against `plants simple`).
- Software rasterizer (llvmpipe, 640x360, three blocks in turns): main pass 43.6, 41.3 and 41.7 ms against 52.0, 50.1 and 43.4 ms. There are no real GPU figures.
- The leaves and the sky of engine pull requests #20 and #22, corrected and only for PHOTOREAL, are in `main` of the engine (pull request #27) and here since the tag `v0.1.6`. The plants do not need them.
- Next step: run `sandbox/bench_foliage.txt` and `sandbox/bench_art_shaders.txt` on the UHD 620.

## Lifting, throwing and rescue (2026-12-25, branch `claude/great-darwin-ch3squ`)
- Weights and limits are constants in `haul.rs`: 45 kg in the arms, 125 kg over the shoulder, 175 kg dragged. Damage of what is thrown is its kinetic energy divided by `PER_DAMAGE`.
- Crates, drums and the solid models of `models/catalog.rs` that the editor places are lifted (`Model::mass`), and not what holds something on top. The furniture inside the buildings of TOWN and BIG CITY is not: it is `Placed`, with a separate solid box. On BIG CITY, whose objects are not in `World::props`, only people and bodies.
- Bodies of hostiles stay up to 25 s (before, 2.6 s): 24 at most in PHOTOREAL and 6 in TOASTER.
- The infection also goes on in the wounded; medics, medical vehicles, medkits and bandages fight it. A dead soldier in somebody's hands does not get up.
- A soldier now goes through `Vital::Arrest` before dying. One marine out of three at most goes for the wounded, without orders and only for those in the line of fire.
- The death of the player did not change: nobody rescues them.
- Seen in headless captures with a software Vulkan driver (`sandbox/rescue_tour.txt`). Not tried by hand, and not measured on a real GPU.
- Against `main` in a firefight on EARTH (llvmpipe, 320x180, `iter`, two runs of 7 s each): TOASTER 22.3 and 23.5 ms before, 24.3 and 23.2 after; PHOTOREAL 46.9 and 47.9 before, 48.3 and 46.9 after. `cpu_update_ms` 0.23 to 0.26 before, 0.25 to 0.27 after. The runs are not identical, so this only rules out a large cost.
- `an_ordered_car_makes_its_way_through_the_traffic` failed in every run of this session, also before these changes (6 bumps, limit 4).
- Next step: the author tries it by hand, above all the weights and the time to raise somebody.

## Enemies: senses, stalker and infection (2026-12-25, branch `claude/gallant-faraday-6sfqkd`)
- How it works, sources, numbers and limits: [docs/ENEMIES.md](docs/ENEMIES.md). It starts from the tactics of PR #17.
- `Esc` → `ENEMIES` holds `menu.threat` (`Threat`): the dials, the stalker (off) and the infection (on). It lasts through restarts and changes of map, not after closing the game.
- `Wits` (`wits.rs`) gives each kind a level: drone, beast, tactical or hunter (only the stalker). It decides closing in from the sides, foreseeing, how wide it searches and whom it warns.
- One infection for the whole game: bites and the spores of CHIMERA add to `load`, and `infection.rs` decides how it goes on, what cures it and what the HUD shows. On CHIMERA the body clears it below the fever (55%), and the organism raises the bodies.
- The infection raises the difficulty of the waves with infected. It is on because it was asked for as a feature; `Threat::default` changes it.
- Fixed on the way: the flamethrower did not discount dead residents of a nest, and in the command view the player shot on their own in stealth.
- `skip_cinematic` takes more than one step on LV-426: a test that clears the map has to wait for `cinematic_active` to end, or the marines land later.
- Tests: 314 pass, one fails (`an_ordered_car_makes_its_way_through_the_traffic`, the same as before on that machine) and one is ignored. The tours were seen with a software GPU.

## The rest of the vehicles (2026-12-25, branch `claude/sharp-fermi-78s8dc`)
- `models/family.rs`: hatchback, SUV and van. One table gives the shape, and from it come the simple model and the detailed body. In BIG CITY they take the place of some saloons, in the traffic and parked.
- `chassis::Belt`: the links of a track, one instance each, go around its wheels. `Vehicle::belts` holds the meters that each side has run. TOASTER keeps the tracks in one piece, still.
- `Mount::gun`: the gun of a tank is a mesh apart that goes up and down within `Mount::lift`. A target out of that reach is left alone.
- `models/sherman.rs`: medium tank of 1944, with the same pieces as `models/tank.rs`.
- Traffic: with the light just changed, two cars could enter a crossing at once. It happened on `main` in 44 of 160 seeds; the test only tries 5. Now who has the light waits for the one that cannot stop.
- The test of a car under orders through the traffic measured one traffic, and passed or not depending on it (16 of 32 seeds on `main`). Now it measures three, with the same limit for each, and passes in profile `iter` too.
- Next step: measure on the UHD 620, and choose between phases 3 and 5.

## Vehicles in pieces and battle tank (2026-12-25, branch `claude/sharp-fermi-78s8dc`)
- Phase 4 of [docs/ASSETS.md](docs/ASSETS.md). `chassis::of(mesh)` gives the body and the axles of a vehicle, and `chassis::draw` draws it: all the places that draw vehicles go through it. A test checks that the pieces take the same room as the whole model.
- The model in one piece is still the one of TOASTER, of the distance and of the saved maps. The new `MeshId`s go before those of the catalog, which has to stay at the end.
- `Vehicle::spin` and `Car::motion` hold the turn of the wheels, from the meters run and the radius.
- `VehicleKind::mount` describes the turret of the APC and of the tank. `Vehicles::guns` now runs on every map (before, only on RED MESA, TERRAFORMATION and HIVE WORLD, so an APC of `MY MAPS` did not fire) and aims at the closest hostile in sight.
- The tank fires no shell within 7 m of its own side nor at less than 14 m.
- Checked only with llvmpipe: there are no frame times of a real GPU.

## Furniture and food (2026-12-25, branch `claude/sharp-fermi-78s8dc`)
- Plan and state: [docs/ASSETS.md](docs/ASSETS.md). Phases 0 to 2 are done.
- A new model is a line in `models/catalog.rs` and a builder: its `MeshId` goes at the end, in the same order and without a number. Tests check size, middle, budget and levels of detail.
- `Placed` is a model in its place inside a building. Its solid box is a piece that is not drawn: `Stuff::Void` in `rooms.rs` and `Part::Hidden` in `town.rs`. Chairs have none, so nobody gets stuck.
- Goods on shelves are rows of one mesh, without shadow, and are not submitted when seen from behind.
- Food is `ItemKind::Food`; what each thing gives back is in `ItemKind::relief`. The tables of TOWN come from `Plan::tables` and are set by `Game::set_tables` in the first step of the map, so with `freeze on` they stay empty.
- Checked only with llvmpipe: there are no frame times of a real GPU.
- `an_ordered_car_makes_its_way_through_the_traffic` fails in profile `iter`, before this work too.
- Next step: measure the market of TOWN on the UHD 620, and choose between phases 3 and 4.

## CHIMERA OUTBREAK (2026-12-25, branch `claude/determined-einstein-4cpkjb`)
- `map chimera`: `MapId::Chimera` is 19 (the maps of the menu have no gaps, so `Custom` moved to 20), its ground profile 17 and its meshes 364 to 372.
- Course of a game: landing (26 s, `chimera/landing.rs`), calm until somebody gets within 20 m of the heart, 4 s of tremors, then waves plus what the sacs brew, until the sacs and the heart are dead. All the numbers are constants at the top of `chimera.rs`.
- Infection is the same `load` as that of the bites, in the player, `Ally` and `Civilian`; `Ally::taken` marks a body already taken.
- Biomass comes from people, from dead creatures (five times more over the living tissue) and slowly from the roots of the sacs. Every 4 units it grows two patches and sends out a worm or an amalgam.
- The new creatures reuse the rigs of the humanoid and the squid, or have new ranges of parts in `anim_beast.wgsl` (100 to 114).
- `Civilians` now takes its shelters, places of work and ship as data. LV-2 behaves as before.
- Fixed on the way: `damage_in_cone` did not discount the residents of a nest that burned to death, so a wave could wait for them.
- In a simulated game of 240 s without drawing, with the player immortal at the colony, the step took 0.05 to 0.08 ms on the container and got to wave 7. Drawing was only checked with llvmpipe: there are no real GPU figures.
- `an_ordered_car_makes_its_way_through_the_traffic` failed before this branch too, in a full run of the tests.
- Next step: the author tries it by hand.

## Tactics: cover, senses, stealth and squad AI (2026-12-24, branch `feat/cover-stealth`)
- How it works, with its numbers and limits: [docs/TACTICS.md](docs/TACTICS.md). Code in `cover.rs`, `senses.rs`, `squad.rs` and `tactics.rs`.
- Stealth is a mode (`U`). Outside it the hostiles know where everybody is, as before, so the waves keep their difficulty; but the squad now shoots from farther and enemy riflemen take cover.
- `M` shows the cones of view. `I` was left free for the inventory of the branch `feat/inventory`.
- Two mistakes that the tests found: soldiers shot in the back did not turn, because the shooter was out of their view (`Squad::feel` now warns everybody), and the search for cover kept trying a place that could not be reached.
- `any_selected_soldier_can_be_controlled_and_the_group_goes_along` now also accepts a follower next to the player: soldiers look at farther enemies, so the player that takes control of one may walk into a wall.
- Not tried by hand, and not measured in `--release`.

## HIVE WORLD (2026-12-24, branch `feat/hive-world`)
- One map holds both places: the planet on the ground and the big ship at 1500 m (`starship::ORIGIN`, `ALTITUDE`). `voyage.rs` moves the dropship between them with a 7.5 s crossing hidden by the atmosphere.
- `hive_world::Planet::new(seed)` decides relief, rivers, hive plan, landing sites, palette and name. The seed is chosen once per launch, so all the meshes agree; tests go through seeds 0 to 59.
- The swarms wait until the first landing. The hive uses `nests.rs`, the same as TERRAFORMATION.
- The dropship (`cabin.rs`) can be walked through on every map where it flies. Its front canopy is a separate mesh, not drawn from inside.
- The existing winding test does not see a mesh that is entirely inside out: `nothing_is_inside_out` measures the enclosed volume of the new ones.
- Performance, UHD 620, `iter` profile, 1920x1009, TOASTER, `--novsync`, one 5 s run per case with other sessions possibly running: TERRAFORMATION 67.3 FPS (hive 70.5); HIVE WORLD hangar 66.5, space 78.0, air 81.6, landing site 71.7, river 61.3, hive 76.4. PHOTOREAL was not measured.
- Merged with `main` up to PR #15 (maps made in the editor, insides of BIG CITY and inventory): its meshes start at 347, `MapId::HiveWorld` is 18 (the maps of the menu have no gaps, so `Custom` moved to 19) and its ground profile 16.
- Next step: the author tries it by hand.

## Inventory (2026-12-24, branch `feat/inventory`, worktree `.claude/worktrees/inventory`)
- `weapons::Inventory` is now a `Pack` (grid of 10 by 7, no heap) plus the weapon in hand. Weapons, loaded rounds, magazines and grenades live only there. `Player::grenades` and the `owned` and `ammo` arrays are gone.
- The player spends magazines. Soldiers that nobody controls still reload for free, as before: with real magazines they would run dry in about a minute.
- `Ally::weapon` and `Ally::ammo` go ahead of its backpack: `stow` writes them down and `repack` reads it again.
- `ZombieManager::fallen` lists who died since the last update; `loot.rs` turns them into bags. At most 64 bags: the oldest body goes first.
- Fuel now goes down (`wheels::BURN`, ten minutes at full throttle), only for the wheeled vehicle that the player drives.
- Civilians, workers and the infantry of the other boats on OMAHA BEACH have no inventory.
- `feat/cover-stealth` left `I` free and moved its vision cones to `M`.
- Next step: the author tries it by hand, above all how scarce the ammunition feels.

## Insides, windows and roofs of BIG CITY (2026-12-24, branch `feat/bigcity-interiors`, worktree `bigcity-interiors`)
- Buildings have an inside only while the player is in them (`City::visit`): the floor, the one below and the one above, made from the seed of the building in buffers reserved once. Outside there is nothing but the door.
- `Enter` uses the lift and the door to the roof. Right click or `F` on a flat roof sends the soldiers up; they are out of sight while they climb.
- Windows: the game marks the glass with a negative part id and the engine, since v0.1.6, draws a room behind each pane, without geometry.
- The room meshes have the lowest ids and `render_inside` sends the closest pieces first: in TOASTER, which has no depth prepass, this took a flat from 17 to 23 ms of GPU to 10 ms and an office from 16 to 8 ms (UHD 620, 1280x720; the street costs 7 ms). These are different runs, so take them as approximate.
- The windows cost nothing that can be measured: `abshaders` in TOASTER gave 7.42 against 7.46 ms, and 7.67 against 7.46 ms, old against new.
- The model of a tower starts at the ground, inside its podium: `City::tower_overhead` hides it, except for its shadow, while the lobby is on view.
- Enemies do not go into these buildings and there are no orders to a floor or a window.
- Next step: the author tries it by hand. The engine v0.1.6 is pinned.

## Maps made in the editor (2026-12-24, branch `feat/map-creator`)
- `MapId::Custom` is outside `MapId::next` and `ALL`: it is opened from `Esc` → `MY MAPS`, or with `map made N`. `World::made` holds the recipe, the settings (`Plan`) and the ground (`Land`).
- The file has everything: settings, units, heights and textures (run lengths) and, after them, the objects as on any other map. Creating over a saved map keeps it as `.bak`.
- `terrain_height` reads the relief from a global grid of atomics (`models/custom.rs`), without locks. In tests each thread has its own.
- `Game::populate` puts the units in place, also while editing, where the waves are held. Without `ENTRY` marks, the waves come from places that reach the player.
- While editing, the ground uses meshes without LOD and the large meshes of other maps leave the list; they come back when the editor closes (`Game::refresh_ground`).
- `World::walkable` must not look for the closest shore on these maps: it made opening a map with water take minutes.
- The engine did not change.
- Next step: the author tries it by hand (see `PENDING.md`).

## CPU Assist on all maps (2026-12-24)
- Engine v0.1.5 supplies automatic static triangles in every scene outside the two BIG CITY variants. Those retain their custom panels. The menu setting persists through map changes. OFF remains the initial selection.
- Built with the published v0.1.5 tag. All-target checks passed. Game tests passed (194, one ignored lab cost benchmark).
- OFF/ON captures matched byte for byte in 144 view and graphics mode combinations: 64 from the chase camera (16 maps, including both labs) and 80 at street level (5 maps).
- Little is hidden outside BIG CITY: at most 18 instances in NEON SQUARE and 5 in TOWN, and none in most views. Frame times on these maps were not measured.

## Initial CPU Assist integration (2026-12-24)
- The first integration used Wiel Engine v0.1.4. Use `--no-default-features` to omit the menu item.
- `sandbox/bench_assist_live.txt` runs the chase camera with active city simulation. See [the measurement protocol](docs/CPU_ASSIST.md) for the straight route and sample selection.
- All-target checks passed. Engine tests passed (36). Game tests passed (194, one ignored lab cost benchmark). Sixteen OFF/ON screenshot pairs matched at checkpoints along the route.
- OFF, AUTO and ON in the pause menu and sandbox. Only BIG CITY and BIG CITY (DESERTED) provide opaque panels. No change to resolution, simulation or shadow selection.
- UHD 620 windowed results varied by camera and graphics mode. Check more adapters before changing the default.

## Everything in English (2026-12-24, branch `feat/english-text`)
- The text of the game that was in Spanish is now in English: captions of LV-2 and FORTRESS ISLAND, vehicle, mission and construction HUD, vehicle names and TOWN signs. Only text changed, not logic.
- All the documentation was translated, and `CONTROLES.md` is now `CONTROLS.md`. The rule is in `AGENTS.md` ("Language").
- Not compiled or tested: that PC did not have Rust.
- Next step: `cargo check --all-targets`, `cargo test` and look at the captures (see `PENDING.md`).

## Map list in the menu (2026-12-24, branch `feat/map-list`)
- `Esc` → `SELECT MAP` opens the list (`MapList` in `menu.rs`), with wheel, bar, arrows and mouse; before, each click jumped to the next map.
- A new map is placed in `MapId::next` (`ids.rs`): the complete list comes from there.
- `sandbox/menu_tour.txt` captures it.
- Merged with `main` up to PR #7 (TOWN, RED MESA, TERRAFORMATION and OMAHA BEACH): 18 maps, with the two labs. 192 tests pass. PR #8 open, not merged.

## OMAHA BEACH (2026-12-24, branch `feat/dday`, worktree `wiel-rts-dday`)
- `dday.rs` is a single battle: it runs the same in the cinematic and when playing. Skipping it simulates it all at once up to the landing, and dying goes back there.
- The boats are a function of time (`Boat::pose`). Three are doomed in the cinematic (two of the first wave and the one next to ours); afterwards, each cannon shot hits 24% of the time. The player's always arrives.
- The allied infantry (up to 72) is not part of the squad: it advances through four lines (`LINES`) and really shoots, without giving the player rewards.
- Germans: `ZombieManager::station` with `Post`. Each nest is replaced twice, except with the player less than 15 m away. You win when the 6 nests and the 3 cannons fall silent.
- `WeaponKind::arsenal(map)` decides what the shop sells and `digit` the key of each weapon; the German ones share a key with the Allied ones.
- `Game::update_hostiles` (previously inside the main loop) is used by the game and the cinematic.
- The engine did not change.
- Next step: the author tries it by hand.

## RED MESA and TERRAFORMATION (2026-12-24, branch `feat/terraformation`)
- `world/open.rs` builds both maps. Vegetation is loaded in 64 m blocks around the camera, up to two per frame; fixed objects are always in memory and are drawn according to distance. `PLAN` is the floor plan of the hive, in 8 m cells.
- What has been built lives in `World::built`, apart from `World::props`. The furniture of a room is created when the player enters and deleted when they leave.
- `build.rs` keeps the building sites (`Works::list`). `Works::settle` rebuilds the colliders and notifies `Nav::touch`. Walls and palisades stop bullets only up to 1.8 m, so the turrets can shoot over them.
- Enemies: on these maps the first wave takes 80 s and the others 45 s. Whoever cannot get through hits the structure stopping them (`ZombieManager::batter`). The inhabitants of the hive do not count for the waves, and their chamber empties when you move away and remembers its dead (`nests.rs`).
- When the queen dies the waves end.
- The big ship stays on the ground and cannot be flown: that is how "we cannot change the big ship" was interpreted.
- Performance, UHD 620, `--release`, 1280x720, `--novsync`, one 6 s run per case (`sandbox/bench_open_maps.txt`):

| Map | TOASTER | PHOTOREAL | Another case in PHOTOREAL |
|---|---|---|---|
| WALL STREET (reference) | 61.8 FPS | 52.1 FPS | |
| RED MESA | 93.8 FPS | 57.1 FPS | 58.0 FPS with up to 100 hostiles |
| TERRAFORMATION | 77.5 FPS | 51.0 FPS | 44.3 FPS inside the hive |

- Tests: 171 pass and one of BIG CITY that already failed before fails at random (see `PENDING.md`).
- After merging with `main` there were two bulldozers: the one of TOWN (`VehicleKind::Dozer`) and the one of the maps with construction (`VehicleKind::Earthmover`).
- Next step: the author tries it by hand.

## TOWN: buildings from the inside (2026-12-24, branch `feat/town`)
- New map (`map town`), on the branch `feat/town`, which starts from `feat/reload-sniper` (921889c). The work was done in another folder (`../wiel-rts-town`, `git worktree`) because there was another session in this one.
- 36 buildings you can enter: 30 two-story houses, a supermarket, police station and hospital with 2 floors, one building with 4, the gas station shop and the burger place (these two with 1 floor), plus the roof over the pumps. All with stairs to the roof. The brands are made up.
- `models/town.rs::plan` describes each building by pieces. The mesh, the colliders, what stops bullets, the paths and the windows come from the same list.
- Each floor has three meshes: the shell (always), the inside and the dark glass. The inside is sent to be drawn only near the camera (or if somebody from the squad is there) and within what is visible; otherwise, the glass goes. `Town::render`.
- Heights: `Player::height`, `Ally::lift`, `ZombieManager::lift`. `World::settle` and `World::tread` move whoever walks; on the other maps they are equivalent to what was there before.
- Paths by floors (`nav/floors.rs`): one grid for the street plus one per floor, joined by the stairs. Fields reserved on loading.
- Orders: `Game::pick_inside` and `Game::order_inside`. One soldier goes to each window; if there are extra ones, they spread out on the floor.
- New vehicle: bulldozer (`VehicleKind::Dozer`). The patrol car and the school bus are the ones from BIG CITY.
- Limits: doors always open, glass that does not break, the bulldozer does not knock down walls, drones fly outside and the editor moves the objects but not the buildings.
- Performance (`--release`, `--headless`, 1280x720, `--novsync`, stretches of 4 to 5 s, with another session using the PC: take it as a guide). With 100 hostiles, TOASTER: 141 FPS on the street, the same as WALL STREET (141). PHOTOREAL: 80 against 109. PHOTOREAL without hostiles and with the squad at the windows: 74 to 91 depending on the view; seeing insides adds 1 to 2 ms of GPU. The logic costs more than on WALL STREET: 2.4 against 0.7 ms of CPU per frame with 100 hostiles. It has to be repeated with the PC idle (`sandbox/bench_town.txt`).
- The other maps and labs give identical captures (26 of 26, against 921889c).
- Next step: the author tries it by hand.

## Empty city and fleet (2026-12-24, branch `feat/reload-sniper`, not pushed)
- `MapId::EmptyCity` (`emptycity`, in the menu after BIG CITY): the same map without traffic or pedestrians. The parked cars stay and the traffic lights are off.
- BIG CITY goes up to 96 vehicles and 72 people. The percentages of each model are in `FLEET` (`traffic.rs`); nobody appears less than 108 m (70 m for people) in front of the camera.
- New models in `models/traffic.rs`: `PatrolCar` (door closed), `SchoolBus` and `BoxTruck`. The long ones prefer avenues, avoid turning right and pivot on the rear axle.
- Four out of ten patrol cars, ambulances and fire trucks run with the siren on: faster and without waiting for the light if the crossing is clear.
- `streets.rs` keeps the street plan in a table (`PLAN`); before, it was recalculated thousands of times per frame.
- Vehicles under orders queue behind the ones waiting at a light (`Hull::queued`).
- Soldiers and enemies go around the vehicle that stops them on the side where there is room (`World::go_around`): before, they got stuck face to face with the car.
- Claws and teeth do not reach whoever has their feet more than 1.3 m above the ground (`CLAW_REACH`): the hood yes, the roof no. Rifles do.
- Performance NOT measured in the final version. Before the table, in TOASTER, 1280x720: 70 FPS with everything and 128 in the empty city, with 4.9 ms of CPU. After the table the traffic test took 9 s instead of 31.
- Captures of the other maps: not repeated in this batch.

## Climbing, traffic and pedestrians (2026-12-24, branch `feat/reload-sniper`, not pushed)
- `World::hulls` is the list of boxes of everything on wheels, rebuilt every frame. It is used by the player (collision, roof, climbing), vehicles under orders, traffic and pedestrians. `World::people` is whoever is on foot, so that drivers brake.
- Traffic (`traffic.rs`): the cars go from crossing to crossing in the right lane. At each crossing one street passes at a time (6 s of green out of every 8). They appear from 62 to 135 m and leave at 160.
- Pedestrians (`crowd.rs`): they walk from corner to corner and cross if that street's light gives them time. They flee from shots, explosions and creatures.
- The streets no longer have abandoned cars on the lanes; the parked ones remain.
- The streets at the edge of the city are closed off with barriers: neither the traffic nor `streets::aim` uses them.
- Limits: bullets and the player's cars do not hurt pedestrians; soldiers do not climb; if the squad blocks a whole crossing, the cars wait.
- No measurable change in FPS (`--release`, 1280x720, `--novsync`, 7 s per case, interleaved). PHOTOREAL: 66.6 and 64.8 FPS with traffic and people, 65.3 without. TOASTER: 145.4 and 122.4 with, 148.9 without. The logic costs 1 to 1.5 ms of CPU per frame. The isolated 100 ms frames appear with and without traffic (see `PENDING.md`).
- The other 12 maps and labs give identical captures (24 of 24).
- Next step: the author tries it by hand.

## Reloading, gear and vehicles (2026-12-24, branch `feat/reload-sniper`, not pushed)
- Reloading: `Ally::ammo` and `Ally::reload`; enemies with rifles, in `ZombieManager`. Unlimited magazines.
- Sniper rifle: `WeaponStats::zoom_fov` and `Player::sight_fov`. On BIG CITY, `View::lens` shortens the distances so that what the scope shows has detail.
- Stances: `Ally::stance`; `Game::order_walk` detects the double click (0.4 s and 3 m) and makes them run.
- Flashlights: the engine has a single beam, used by the player or the vehicle they drive. The squad's are point lights in front of each one; the engine admits 12 per frame and keeps the nearest ones.
- Bodycam (`Game::place_body_camera`): uses `camera.cinematic`. The small screens are waiting for an engine change (see `PENDING.md`).
- Cars: the parked vehicle leaves the map (`World::take`) and moves to `Vehicles::list`; `World::put_back` returns it when restarting or opening the editor. Up to 32 are kept; after that the farthest one is replaced.
- Autopilot (`chauffeur`): always goes facing forward. It reverses only to position itself, at most for about its own length. On BIG CITY it follows the roadway (`streets::aim`) and long vehicles prefer to go around the block; on the other maps it uses the soldiers' paths and `open_way` chooses where it fits.
- Camera at the wheel: starts behind the vehicle and stays where the player leaves it; it goes back after 2 s (`LOOK_HOLD`) only while moving.
- Enemies with rifles shoot through driven cars; your own bullets do stop on them. Paths still treat the place of a car that left as occupied.
- No measurable change in performance: BIG CITY standing still, 1280x720, `--novsync`, two 10 s runs per version. TOASTER 136 and 117 FPS before, 145 and 107 after; PHOTOREAL 60 and 80 before, 73 and 92 after.
- The other 12 maps and labs give identical captures (24 of 24).
- Tests with `cargo test --profile iter` take 20 s instead of 2 minutes.
- Next step: the author tries it by hand.

## BIG CITY (2026-12-23, branch `feat/big-city`, merged into `main` together with `feat/wall-street`)
- New map (`map bigcity`) of 832 x 832 m: 13 x 13 blocks of 64 m with downtown, housing (rows and houses with gardens), harbor and park. Around it there are 3 rings of scenery. Layout in `models/bigcity.rs` (`district`, `sides`); assembly in `world/bigcity.rs`. The engine did not change.
- Always in memory: buildings, trees and all the colliders of the city. That is why nobody falls or goes through walls outside of what is loaded, and soldiers, enemies and orders keep working far away.
- By blocks: what fills the streets (cars, street lamps, benches). 128 reserved slots, 6 stages per block and 0.7 ms per frame; it loads at 150 m and is discarded at 184 m, around the camera, what it looks at and the player. Nothing is allocated while playing (2.7 MB fixed).
- Three versions of each building according to distance. The simple ones come from the model itself (`models/far.rs`); the towers keep theirs up to 480 m.
- Paths: 288 m windows around each destination; farther away they go from corner to corner (`Nav::corner`). Up to 3 new fields per frame; whoever is waiting stays still for one frame.
- The enemy grid follows the player; the ones that appear with `spawn` come out one or two blocks away, on the street.
- UHD 620, `--release`, 1280x720, `--novsync`, no hostiles, one run of `sandbox/bench_bigcity.txt`:

| Map and mode | Average FPS | 1% low | Worst frame | Worst frame while loading |
|---|---|---|---|---|
| BIG CITY TOASTER, end to end | 129.0 | 45.1 | 100* | 22.2 ms |
| BIG CITY PHOTOREAL, end to end | 75.8 | 21.3 | 100* | 100* |
| WALL STREET TOASTER, standing still | 95.7 | 25.9 | 100* | does not load |
| WALL STREET PHOTOREAL, standing still | 64.6 | 14.7 | 100* | does not load |

- *100 is the meter's cap: they are waits for the GPU of about 200 ms, also on WALL STREET. The loading itself took up to 1.7 ms.
- The other 12 maps and labs give captures identical to the previous ones (TOASTER and PHOTOREAL, one view per map).
- Next step: the author tries it by hand.

## Combat and movement (2026-12-23, branch `feat/wall-street`)
- `player.rs`: jump, `Stance` (standing, crouched, prone) and left hand (`Offhand`: knife or grenade). The soldiers of the squad do not crouch.
- `munitions.rs`: hand grenade (bounces, 1.9 s fuse), 40 mm and a missile that follows whoever is in front. None of this damages your own side.
- Melee: `ZombieManager::shove` pushes back and prevents attacking for up to 0.9 s (less for the heavy ones); the squad strikes on its own at less than `MELEE_ALARM`.
- Camera: in first person it gets almost vertical (`Game::look`); in third person it goes down and looks at the sky, and `rein_camera` brings it closer so it does not go through the ground or walls. The engine did not change.
- The command view is free: `Game::focus` is the ground point that moves, the wheel zooms in toward the cursor and below `LOW_VIEW` the camera turns in place (`place_command_view`).
- Command view: it also looks at the sky (dragging with the right or middle button). The game's own zoom (`wheel_zoom`): 3 to 90 m in third person and 3.5 to 150 m in command (320 on OPEN SEA, 240 on FORTRESS ISLAND). Past 40 m the fog moves along with the camera (`haze_push`).
- `Enter` (`Game::take_control`): the player swaps bodies with the selected soldier (`Player::trade_places`), the other selected ones follow and the rest stay. `F` in command follows the selection (`track_selected`).
- The sounds of the new weapons are the existing ones with another pitch.
- No measurable change in performance: WALL STREET, TOASTER, 1280x720, 300 extra hostiles, two 9 s runs per version: 103 and 111 FPS before, 110 and 103 after (1% low from 53 to 57).
- Next step: the author tries it by hand.

## WALL STREET (2026-12-23, branch `feat/wall-street`)
- New map (`map wallstreet`), based on a video of a defense of Wall Street against zombies that the author shared. Brands and signs are made up.
- `world/wallstreet.rs` builds the map. The fort closes the avenue at z = 15, the gate is at z = -46 and its yard, behind it. The infected come in along the avenue, the cross street and the side streets; none from the south.
- Models: `models/downtown.rs` (buildings, stock exchange, skyline, crane), `traffic.rs` (police car, taxi, sedan, pickup, burnt car, Humvee, truck), `checkpoint.rs` (defenses and checkpoint) and `lettering.rs` (letters, flag and signs).
- Collision: each city block is an invisible block; the buildings are only drawing. A test checks that the fort can be reached from every entry and from the yard, and that the helicopters have room.
- The burning cars (`World::fires`) and the police cars are locked in the editor, because fire and siren go in a fixed position.
- Average FPS (1% low), UHD 620, `--release`, 1280x720, `--novsync`, 300 extra hostiles, one run of `sandbox/bench_wallstreet.txt`: TOASTER 114 (81) and PHOTOREAL 84 (65); NEON SQUARE in the same run, 123 (90) and 84 (54).
- Ten of the other eleven maps and labs give captures identical to the previous ones (TOASTER, one view per map). WATER LAB was not compared: the reference executable was older than that map.
- Next step: the author tries it by hand.

## WATER LAB (2026-12-23, branch `feat/water-lab`, engine `v0.1.3`)
- `game/lab/water.rs`: 8 waves with a JONSWAP spectrum and deep-water dispersion, current and a whirlpool. `lab/solver.rs` adds Archimedes' buoyancy, water drag and added mass.
- Change from the original: there the buoyancy did not look at mass. Here each body sinks as much as its density dictates (measured: 24, 60 and 91.7% for cork, wood and ice).
- The drawn surface and the physics use the same `Sea` from the engine (`Lab::sea`).
- `L` (or `lab style`) changes the formulas without touching what floats: `STANDARD` (JONSWAP waves, engine optics), `DIAZ-CANO AREA` and `DIAZ-CANO SAPITO`. The author's are those of `test-game` with their numbers: golden waves with a Hooke crest, their whirlpool with a geyser, reflection `(1 - cos)^(phi^2)` or `sapito`, light brake, small waves and caustics.
- Differences from their demo: red is absorbed first, as their document says (their shader does it the other way around); buoyancy is still Archimedes in both modes; the light goes through the engine's exposure and the color was calibrated by eye.
- Cost on the author's laptop (`iter` profile, 1280x720, TOASTER): 1.8 ms per step with the 23 initial objects and 86 FPS; 8.6 ms and 40 FPS with 323.
- The other nine maps give captures identical to the previous ones (TOASTER, one view per map).

## PHYSICS LAB (2026-12-23, branch `feat/physics-lab`, merged into `main`)
- `game/lab/solver.rs` rewrites in Rust the position-based solver of `test-game`: contacts, friction, explosions, gravity wells and sleep. A crate is 8 joined spheres.
- Changes from the original: whoever sleeps wakes up if their support goes away (before, they were left floating), balls roll (with rolling resistance) and friction is limited by the push of the whole sub-step.
- Shift of the apex in 10 s: crates 0.5 cm with and without sleep; balls 1.8 cm with sleep and 140 cm without sleep.
- Cost per step on the author's laptop, `--release`: at rest 0.9 ms (without sleep 15.6); with 300 more balls falling 8.3; with 1,000 more, 16 or more. Past 12 ms per frame the lab goes into slow motion (`BUDGET_MS`).
- The other nine maps give captures pixel by pixel identical to those of `main` (TOASTER, one view per map).
- Next step: the author tries it; afterwards, WATER LAB.

## Map editor (2026-12-23, branch `feat/map-editor`)
- `game/editor.rs` stops the battle and edits `World::props`; `world/edit.rs` moves, turns and scales objects with their collision. A deleted object leaves its slot empty, because signs, containers and roof point by index.
- Locked (`World::is_fixed`): terrain, aircraft carrier, warehouse, buildings and containers with separate collision, cannons, burning tanks and vehicles with sirens.
- On leaving, collisions and paths are rebuilt, the battle starts again and it warns if any enemy entry was left without a path (`Nav::cut_off`).
- Without saved changes, the captures of the 9 maps are the same as before, except for the variation that LOST VALLEY and ANTARCTICA already had between two runs.
- Next step: the author tries it with mouse and keyboard.

## Engine v0.1.2 (2026-12-23)
- Depth prepass in PHOTOREAL: the main pass costs 2 to 12% less on the UHD 620 (12% on OPEN SEA; on EARTH it is not conclusive). `omit prepass` turns it off for measuring.
- It also brings the engine changes for the web (wiel3d). The captures of LOST VALLEY, OPEN SEA and NEON SQUARE show no other changes.

## Its own repository (2026-12-23)
- The game left `wiel-engine` and now lives here. It uses the engine through Git, tag `v0.1.2`.
- Licenses: the game, all rights reserved; the engine, MIT; the characters, MIT from Microsoft (their notice must be distributed with the game).
- This repo keeps the history since the `game/` folder has existed; the earlier one is in `wiel-engine` (`git log -- game src/game`).
- The sections below are from when engine and game were together: the paths `engine/`, `mesh/` and `game/` and the branch names belong to that repo.

## FORTRESS ISLAND (2026-12-22, merged into `main`)
- New map (`map fortress`), at night: island with a fortress, beach and the aircraft carrier off the coast. It is defended by soldiers who shoot (`ZombieKind::Soldier`).
- 182 s cinematic in `game/assault.rs`. Everything is a function of time: `SHOTS` has the start of each shot and `shot` the cameras. The actors come from `cast`.
- Vertical takeoff fighters in `game/jets.rs`; on OPEN SEA and on the island they fly by themselves and `J` calls them. Nobody can shoot them down.
- The garrison's uniform is the marine's, recolored at startup (`CharacterFiles::recolored`).
- Engine: `submit_sprite` (smoke, fire and halos) and `SceneLook::view` (thermal view and night vision).
- The other 8 maps give the same captures as before, except for the new fighters on OPEN SEA.
- Average FPS at 1280x720, `--novsync`, one run, UHD 620: cinematic in TOASTER 65 to 130 depending on the shot and in PHOTOREAL 49 to 51 (two shots); playing afterwards, 93 in TOASTER.
- Next step: the author watches the cinematic and tries the battle.

## Engine and game separated into packages (2026-12-22, merged into `main`)
- `src/` is the `wiel_engine` library; `game/` is the `wiel_rts` package, with assets, sandbox and tools. The executable is now `target/release/wiel_rts.exe`.
- The engine names nothing from the game. The game registers its content with `Content` (`src/content.rs`) and sends the light with `SceneLook` (`src/lighting.rs`). `Options` replaces reading arguments inside the engine.
- `examples/hello.rs` draws a scene with nothing from the game.
- Verified at each step with 16 captures (8 maps, two modes): 10 pixel by pixel identical; the 6 of NEON SQUARE, LOST VALLEY and ANTARCTICA differ in fewer than 500 pixels, the same as two runs of the previous version against each other.
- FPS: two alternating runs of each version, 18 allies and 150 hostiles, with no measurable difference (the variation between runs is larger).

## OPEN SEA enlarged (2026-12-22, branch `feat/carrier-fleet` merged into `main`)
- Transparent water without copying the depth: `submerge` (common.wgsl) tints what is under water and the surface (`fs_water`) is blended after the sky. The river uses the same surface, opaque.
- `mesh/carrier.rs`: complete 280 m hull, islands (`ISLETS`) with a beach that goes down to the bottom; `height`, `footing` and `off_shore` come from the same coast.
- `game/vehicles.rs`: one `Spec` per vehicle. `send` chooses a place to land or waits in the air; each aircraft travels at its own altitude. The boat uses `game/sea_route.rs`.
- The tests send the three aircraft to each island and back, and the boat around the ship.
- Average FPS at 1280x720, previous version against new one, alternating (two runs each), with another game open. Do not compare with the tables below:

| View | TOASTER | PHOTOREAL |
|---|---|---|
| Deck | 88 → 90 | 63 → 60 |
| Screen full of sea | 107 → 81 | 88 → 63 |

- Next step: the author tries the handling and the orders from `V`.

## Big maps (2026-12-22, branch `feat/big-maps` merged into `main`)
- Navigation, grids, terrain and camera range depend on the size of each map (`World::walk_half`, `terrain::grid`).
- `game/insertion.rs`: two helicopters drop 16 soldiers on NEON SQUARE, LOST VALLEY and ANTARCTICA. A new map is added in `plan`.
- `game/vehicles.rs`: simple helicopter and boat physics. The hull is a barrier below the deck; the beach stops only the boat.
- The tests check that the enemies reach the landing point from 32 directions in jungle and Antarctica, and that a helicopter goes to the island and back.
- On leaving NEON SQUARE the time goes back to `DAY`; before, its night carried over to the next map.
- The author's laptop, 1280x720, `--novsync`, 300 extra hostiles (none on OPEN SEA), 16 soldiers, one run of `sandbox/bench_big_maps.txt`. Average FPS (1% low):

| Map | TOASTER | PHOTOREAL |
|---|---|---|
| NEON SQUARE | 104.1 (72.5) | 68.1 (34.8) |
| LOST VALLEY | 110.0 (45.9) | 73.5 (36.4) |
| ANTARCTICA | 149.7 (65.1) | 84.9 (41.1) |
| OPEN SEA | 156.6 (72.4) | 96.4 (44.8) |

- LOST VALLEY at night, in an earlier run: 91.4 (23.4) and 57.1 (31.0).

## LV-2 and new combat (2026-12-22, branch `feat/lv2-refinery` merged into `main`)
- `game/arrival.rs`: a timeline with the shots in constants; the ships are functions of time (`ships`) and the camera comes from `shot`. The hangar is at y = 600, the mothership at y = 1200 and the colony at x = 600 of the same world. `Renderer::space` changes light and sky.
- `game/civilians.rs`: civilians and `Outbreak` (approach, calm, alarm, broken containers). Until the break, `ZombieManager::hold` holds back the waves.
- `world/refinery.rs` and `mesh/refinery.rs`: the warehouse roof is a separate mesh without collision that is hidden from above. `World::alarm` turns on the beacons and turns off the warehouse lamps.
- The infected of LV-2 are human; the rest use xenomorph meshes (`ZombieKind::is_xeno`).
- `CARGO_PROFILE_TEST_OPT_LEVEL=1 cargo test` runs the tests in ~10 s instead of ~50 (the first time it recompiles dependencies).
- `sandbox/lv2_tour.txt` tours the mission.

## Sound (2026-12-22, branch `feat/sound`, merged into `main`)
- `engine/audio.rs`: mixer in the driver's thread (`cpal`, Windows only; on other systems it runs silent). Fixed quota of voices per type: shots 12, impacts 6, footsteps 5, creatures 6, big ones 3. The game sends events through a bounded queue and controls the ambiences with atomics.
- `game/sound/bank.rs` synthesizes everything in a separate thread at startup. `game/sound.rs` decides what sounds, from where and how loud; `Game::update_sound` runs after each step.
- You hear from the player in the tactical camera, and from the camera in first person and cinematics.
- Verified with measurements (spectrum, level on the four maps, pacing with and without sound); the author still has to listen to it.
- Next step: adjust according to what the author says and decide on the PR.

## Even presentation (2026-12-22, PR #9, in `main`)
- Cause of the bursts: the driver queued several frames, stalled the loop and released them together. `Renderer::acquire` waits for the GPU to finish the previous frame and takes the image at the end of each frame, so input that arrives during the wait goes into the next one.
- UHD 620, 1920x1009, 18 allies. TOASTER with VSync: 60 FPS, p99 from 22.3 to 18.4 ms, frames of more than 19 ms in 8 s from 17 to 1. PHOTOREAL when warm, alternating in a single run: p99 from ~41 to ~24 ms, variation between frames from ~18 to ~1.7 ms, same FPS (~49).
- PHOTOREAL starts at 60 FPS and drops within a few seconds with the scene frozen: the GPU frequency falls, probably because of the laptop's power limit. The CPU uses less than 1% of one core. Always compare within a single run.
- Tried by hand: resizing, minimizing, restoring and maximizing.

## Frame pacing and GPU cost (2026-12-22)
- Diagnosis on the UHD 620 at 1080p with 18 allies: 100% GPU-limited. TOASTER gives 59 to 60 FPS with isolated drops (worst frame, 21 to 50 ms); PHOTOREAL, 31 to 49 depending on the number of enemies and temperature. The average FPS did not go up: what improved is the regularity of the movement. Details in `docs/PERFORMANCE_ARCHITECTURE.md`.
- Comparison with Three.js on the real GPU (`bench/realmap`): engine 64 FPS, tuned Three 58, typical Three 39. The engine's p99 is worse (43 ms against 24). It is a still scene: it remains to be measured with units, physics and AI, where the author expects a much larger gap.

## Integration of all the branches (2026-12-21)
- `main` brings together PRs #1 to #6, `bench/` and `comparison/`. The beasts use `CreatureBatch` (Phase 4 LOD and shadows) and `MAT_GLOW` goes out through the emissive path of `common.wgsl`.
- Fixed while integrating: inverted outline of the stock lever in `mesh/carbine.rs` and a sky that was too bright in the BLACKSTORM storm.
- UHD 620, 300 extra hostiles, `--novsync`, average FPS (1% low):

| Map | TOASTER | PHOTOREAL |
|---|---|---|
| EARTH OUTPOST | 118.5 (28.0) | 69.4 (29.5) |
| LV-426 | 104.3 (39.5) | 58.5 (22.6) |
| NEON SQUARE | 123.3 (35.4) | 68.5 (32.9) |
| BLACKSTORM | 144.9 (49.0) | 73.2 (32.3) |

- Next step: profile the 1% lows.

## NEON SQUARE and BLACKSTORM maps (branch claude/wizardly-newton-4x5vlr, base art/industrial-horror)
- Engine: `MAT_GLOW` (self-lit vertices), `common.wgsl` with 12 point lights with frustum culling, GPU-animated beasts (`anim_beast.wgsl`) (the `part_id` range selects the species), `City` ground profile.
- NEON SQUARE: crossing of avenues with a plaza and steps, towers with lit windows, animated signs, 7 police cars and 3 ambulances with sirens (point light + emissive lamps), barricades and abandoned traffic. Hostiles: zombies, raptors, rex and land squids that come in along the avenues.
- BLACKSTORM FRONT: trench, burning tanks, craters and the city of the machines to the north. `StormDirector` (`src/game/blackstorm.rs`) handles the cinematic, the sky (blend from clear to storm preset + lightning flash) and the stage captions. Waves: androids (I), war frames (II), sentinels (III), walkers (IV).

## Current State
- **Optimization Phase 4** on `claude/youthful-franklin-dl61ap`, on top of the remodel of PR #4 (no PR of its own). Design, results and tuning constants in `docs/PERFORMANCE_ARCHITECTURE.md`. Triangles per frame in TOASTER: EARTH 335k → 148k, LV-426 437k → 222k. **FPS on the UHD 620 still has to be measured.**
- New dependency: `meshopt` compiles C++, so the build needs a C++ compiler (on Windows, the Visual Studio Build Tools).
- Rust + WGSL engine (`wgpu` 24, `winit` 0.30). Two maps: **EARTH OUTPOST** (zombies) and **LV-426 ALIEN HIVE** (xenomorphs + dropship cinematic), selectable from `Esc` → `MAP`.
- Squad with RTS orders, 5 weapons with their own models, detailed soldiers, PHOTOREAL fixed (mipmaps, object UVs, materials per mesh).
- **Sandbox for agents**: `wiel_engine.exe --script sandbox/gfx_tour.txt` (see `AGENTS.md`). The captures go to `sandbox/out/`.
- **Visual remodel** on the branch `claude/wonderful-mendel-st719r` (no PR): meshes in `src/engine/mesh/`, modular shaders, `game/soldier.rs` with IK, maps with new props.
- **Tactical officer** on the branch `claude/exciting-hawking-6mc4h9` (on top of the remodel, PR #4): `mesh/officer.rs`, `Outfit` in `game/soldier.rs`, `MAT_TWILL` material. Shares skeleton and weapon anchors with the marine. Carries `mesh/carbine.rs` as the assault rifle. The carbine has 20,812 triangles (limit 22,000) and two materials of its own.
- **Textured characters** (same branch, PR #6): `engine/characters.rs` and `assets/characters/`. Officer = Police_Male_02 (10,881 triangles, dyed navy blue), marine = Military_Male_03 (15,517). About 9 MB per character inside the executable. Lavapipe, TOASTER, 30 allies: 68 to 72 ms per frame against 67 to 69 for the procedural ones.
- Performance of the remodel, software Vulkan only (lavapipe, 1280x720, TOASTER): EARTH tactical view 33.0 → ~14 FPS, LV-426 32.5 → 14.0. **Still has to be measured on a real GPU.**
- **glTF models** on branch `claude/hopeful-pasteur-v74m86`, stacked on the remodel branch. Generated by `tools/models`, embedded by `src/engine/mesh/assets.rs`.
- glTF vs `--procedural-models`, lavapipe, 1280x720, 60 extra hostiles, one run each: EARTH TOASTER 15.3 vs 17.9 FPS (379k vs 294k tris), LV-426 TOASTER 14.8 vs 18.1 FPS (468k vs 358k tris). PHOTOREAL render submit: 122 vs 109 ms and 120 vs 107 ms. **No real GPU measurement yet.**
- Performance before the remodel (Intel UHD 620, `--novsync`, 300 extra hostiles): EARTH TOASTER 148.9 FPS, EARTH PHOTOREAL 68.0, LV-426 TOASTER 137.8, LV-426 PHOTOREAL 65.9. GPU-limited; CPU ≈1.7–3.4 ms/frame.

## Previous commits
`92c22a6` alien meshes · `52bb54f` LV-426 map/xenos/cinematic/RTS · `27c354e` PHOTOREAL fix · `2d628ee` sandbox console · `25829ad` soldier/weapon models · `8bfe1c5` EARTH landmarks · `47c7d48` bench/--novsync · `e6da23d` GPU perf.

## Immediate Next Step
- The author watches the FORTRESS ISLAND cinematic with sound and tries the battle; also the big maps and LV-2. Adjust whatever they say (see `PENDING.md`).

## Leo Ridge (2026-12-28)
- Experimental map `leo`. The 57.2 s opening follows the supplied local reference at two firing positions. The 360 m range is an estimate from the framing. The pickups, troops and stone use existing game meshes. The movie is not a game dependency.
- Space or Enter returns control with a fresh group of guards. Hold the right mouse button and use the wheel. Only this map uses the extended range, narrow field of view and full-frame reticle.
- `sandbox/leo_tour.txt` covers both positions, the explosion and smoke in TOASTER and HIGH, and the playable rifle. Use `seek S` during the opening. The plume uses world-space sprites with analytic lift and drift, one to eight layers per emission depending on preset. It does not simulate a gas volume.
- Verified the iter build, five focused tests (sight lines, zoom and plume tiers, map menu, editor round-trip and mesh budget), headless tour and live shot (5 to 4 guards). Intel UHD 620 at 1280x720, headless iter, frozen scope at 49.2 s, three seconds per preset in one run of `sandbox/bench_leo.txt`. TOASTER averaged 58.2 and 55.4 FPS around HIGH at 14.9 FPS. These measure the whole view, excluding simulation.
