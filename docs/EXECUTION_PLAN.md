# Execution Plan — Wiel RTS & Wiel Engine

> **Purpose**: Sequenced, dependency-ordered execution plan covering every item in the Master Prioritized Backlog ([PENDING.md](../PENDING.md)).
> **Repo boundary (`AGENTS.md`)**: Reusable rendering, culling, texture compression, audio/HUD primitives, and mesh-update APIs go in **`wiel-engine`** (versioned by git tag). Maps, AI, gameplay balance, voices, models, and UI wiring go in **`wiel-rts`**.

---

## Overview & Sequencing

```mermaid
flowchart LR
    S0["Sprint 0<br/>Release v0.1.10 &<br/>Stability Baseline"] --> S1["Sprint 1<br/>Playtesting, UI Polish,<br/>Bug & Test Fixes"]
    S1 --> S2["Sprint 2<br/>Engine Graphics Phase 3A<br/>Velocity, Hi-Z, SRS/LTC"]
    S2 --> S3["Sprint 3<br/>Engine Graphics Phase 3B<br/>SDF GI, FFT Ocean, Impostors"]
    S3 --> S4["Sprint 4<br/>Engine Graphics Phase 4<br/>OVERDRIVE & Dedicated GPU Bench"]
    S1 --> S5["Sprint 5<br/>Voices, Assets Phase 3,<br/>Bodycam & World Features"]
```

---

## Sprint 0 — Release Sync & Clean Baseline (Immediate)
**Goal**: Land SOTA Phases 0–2 (`wiel-engine v0.1.10`) cleanly on `main` in both repositories and validate live visuals.

| # | Repo | Task | Verification |
|---|---|---|---|
| 0.1 | `wiel-engine` | Merge `feat/nextgen-graphics` (PR #48) and push tag `v0.1.10` | `cargo check --locked --workspace --all-targets`, `cargo test --locked --workspace`, CI green |
| 0.2 | `wiel-rts` | Pin `wiel_engine = { tag = "v0.1.10" }`, update `Cargo.lock`, merge `feat/nextgen-graphics` into `main` | `cargo check --locked --all-targets`, `cargo test --locked`, CI green |
| 0.3 | Manual | Author playtest in `HOLLOW STATION` confirming flashlight beam, ceiling lamps, and texture/palette fidelity across `LOW`..`ULTRA` vs `CLASSIC` | Live sign-off by author |

---

## Sprint 1 — Stability, Warnings, UI Unification & Core Bug Fixes
**Goal**: Eliminate flaky CI tests, compiler warnings, traffic glitches, and HUD inconsistencies before adding Phase 3 rendering complexity.

| # | Repo | Task | Files / Target |
|---|---|---|---|
| 1.1 | `wiel-rts` | Clean up remaining `dead_code` and unused import warnings (`cargo check --all-targets` with zero warnings) | `src/game/*.rs` |
| 1.2 | `wiel-rts` | Stabilize flaky & failing tests (`hostiles_reach_the_player_anywhere_in_the_big_city`, `who_follows_the_player_does_not_stay_behind_to_aim`, `a_soldier_pushes_away_whoever_comes_close`, `an_ordered_car_makes_its_way_through_the_traffic`, `the_player_drags_and_carries_a_wounded_and_never_throws_them`) | `nav.rs`, `squad.rs`, `traffic.rs`, `haul.rs` |
| 1.3 | `wiel-rts` | Fix remaining low-speed rear-end bumps in `BIG CITY` traffic and profile isolated >100 ms GPU-wait frame spikes (`--gpu-timing`) | `src/game/traffic.rs`, `src/main.rs` |
| 1.4 | `wiel-rts` | Unify exosuit dashboard and `HOLLOW STATION` / `THE VAULT` title cards onto `src/game/ui.rs`; prepare final game title/logo hook in `menu.rs` | `src/game/ui.rs`, `exosuit.rs`, `hollow.rs`, `vault.rs`, `menu.rs` |
| 1.5 | Manual + Bench | Run idle `--release` benchmarks (`sandbox/bench_hollow.txt`, `bench_bigcity.txt`, `bench_civic.txt`, `bench_town.txt`, `bench_hive_world.txt`, `bench_combat_ai.txt`) and record author playtest tuning for `HOLLOW STATION`, `THE VAULT`, `PROVING GROUND`, `PROVING STATION`, `HOSPITAL SIEGE`, `OMAHA BEACH`, `CHIMERA OUTBREAK`, `HIVE WORLD`, and `BIG CITY` | `LASTCONTEXT.md`, `PENDING.md` |

**Exit criteria**: 100% green deterministic `cargo test --locked` (3 consecutive runs), zero new warnings, baseline `--release` numbers recorded.

---

## Sprint 2 — SOTA Graphics Phase 3A: Motion, Culling & Scalable Local Lights (`wiel-engine v0.1.11`)
**Goal**: Fix temporal ghosting on moving actors, unlock GPU-driven city culling, and break the 12-light cap with physical area & volumetric lights.

| # | Repo | Task | Key Details |
|---|---|---|---|
| 2.1 | `wiel-engine` | **Per-object velocity vectors** (`Rg16Float` attachment) | Carry `prev_model` per instance (`static`, `character`, `creature`), write screen-space motion vectors, feed into SGSR2-TAA (`fs_resolve`) and motion blur (`fs_composite`) |
| 2.2 | `wiel-rts` | Submit previous-frame transforms for soldiers, vehicles, drones, and creatures | `src/game/mod.rs`, `allies.rs`, `vehicles.rs`, `drones.rs`, `zombie.rs` |
| 2.3 | `wiel-engine` | **Two-pass Hi-Z GPU occlusion culling** | Build Hi-Z mip pyramid from depth prepass; compute-cull AABBs into `multi_draw_indexed_indirect` buffer (major win on `BIG CITY` and `TOWN`) |
| 2.4 | `wiel-engine` | **Stochastic Tile-Based Lighting (SRS) + LTC Area Lights + Froxel Volumetric Spotlights** | 16×16 screen tiles, 64×64 LTC LUT for neon billboards/windows/tubes, exponential-depth froxel fog (`160×90×64`) with 6-neighbor variance clipping and spotlight scatter |
| 2.5 | `wiel-rts` | Feed neon panels (`NEON SQUARE`), window strips (`BIG CITY`), fluorescent lamps (`HOLLOW STATION`), and vehicle/chopper spotlights into LTC & froxel APIs | `src/game/hollow.rs`, `vehicles.rs`, `world/city.rs`, `graphics.rs` |

**Exit criteria**: Zero ghosting on moving vehicles/soldiers in TAA, measurable GPU ms drop in `BIG CITY` via Hi-Z, 64+ local lights running at O(1) cost in `NEON SQUARE` & `GRAPHICS LAB`, tag `wiel-engine v0.1.11`.

---

## Sprint 3 — SOTA Graphics Phase 3B: World GI, FFT Ocean, Impostors & Materials (`wiel-engine v0.1.12`)
**Goal**: Deliver off-screen world GI without RT cores, oceanographic water, distant impostor acceleration, and 1K–2K BC7/BC5 materials.

| # | Repo | Task | Key Details |
|---|---|---|---|
| 3.1 | `wiel-engine` | **World-space GI (GI-1.0 / Brixelizer-style) + Rough SSR + Local Cubemaps** | Compute-shader sparse SDF bricks + two-level spatial-hash radiance cache; mip-chain Rough SSR with virtual reflection motion vectors; staggered local cubemap probes |
| 3.2 | `wiel-engine` | **JONSWAP & TMA Multi-Scale FFT Ocean + Shoreline Foam + Chromatic Caustics** | 3-cascade GPU FFT spectrum (deep swells + shallow `OMAHA BEACH` shoaling), Jacobian folding whitecaps (`det(J) < 0`), depth-buffer shoreline foam, projected RGB caustics |
| 3.3 | `wiel-engine` | **Material, Foliage & VFX upgrades** | POM self-shadowing, translucent smoke shadow layer, grass collision + wind in `vs_shadow`, RAM-cached **Octahedral Impostors** (trees & `BLACKSTORM` clouds), projected **Decals pool**, depth-colliding GPU particles, `WTX2` **BC7/BC5 1K–2K** texture pack loader |
| 3.4 | `wiel-rts` | Wire actor positions for grass collision, impostor bake lists, combat impact/crater decals, and expand `Esc -> SETTINGS -> GRAPHICS` | `src/game/graphics.rs`, `effects.rs`, `world/*.rs`, `tools/textures/` |

**Exit criteria**: `sandbox/graphics_shots.py` and `sandbox/bench_graphics.txt` verified on `EARTH`, `NEON SQUARE`, `OMAHA BEACH`, `BIG CITY`, `HOLLOW STATION`, and `GRAPHICS LAB`; classic `TOASTER` and `PHOTOREAL (CLASSIC)` parity preserved; tag `wiel-engine v0.1.12`.

---

## Sprint 4 — SOTA Graphics Phase 4: `OVERDRIVE` ("PC Destroyer") & Dedicated GPU Benchmarks (`wiel-engine v0.1.13`)
**Goal**: Complete the no-compromise `OVERDRIVE` tier with TDR-safe scheduling and benchmark on dedicated GPUs.

| # | Repo | Task | Key Details |
|---|---|---|---|
| 4.1 | `wiel-engine` | **`8192` Shadow Maps + 3–4 Cascade CSM + 64-tap PCSS + ReSTIR Shadow Maps** | Dynamic local-light shadow selection for highest-contributing lights |
| 4.2 | `wiel-engine` | **Planar Water Reflections + Interactive Wakes + 4-Cascade FFT** | High-precision mirror reflections on calm lakes, `OPEN SEA`, and `WATER LAB` |
| 4.3 | `wiel-engine` | **FFT Convolution Bloom + Cinematic Bokeh DOF + Full-Res GI (SDF GI / Radiance Cascades)** | Aperture diffraction starbursts, opt-in Bokeh DOF, full-res indirect bounce |
| 4.4 | `wiel-engine` | **Windows TDR-Safe Dispatch Splitting** | Split ultra-heavy compute/render submissions cleanly to stay well below the 2 s OS TDR timeout even on iGPUs |
| 4.5 | `wiel-rts` | Unlock top ranges in `graphics.rs`, verify 10-second revert at `< 2 FPS`, and publish `--release` UHD 620 + dedicated GPU benchmark table | `docs/GRAPHICS.md`, `LASTCONTEXT.md` |

---

## Sprint 5 — Voices, Missing Assets, Engine Features & Scale (Parallelizable with Sprints 2–4)
**Goal**: Close the remaining gameplay, audio, asset, and simulation backlog from [PENDING.md](../PENDING.md).

| # | Repo | Task | Key Details |
|---|---|---|---|
| 5.1 | `wiel-rts` | **Voices & dialogue expansion** ([docs/VOICES.md](VOICES.md)) | Generate female & new male voices, civilian/scientist/police/military barks, sci-fi station PA / AI alarms, and missing combat radio calls (`Pinned`, `NeedAmmo`, `HereAmmo`, `Resupplied`, `Abducted`, `Cocooned`) |
| 5.2 | `wiel-engine` + `wiel-rts` | **Missing assets Phase 3 & characters** ([docs/ASSETS.md](ASSETS.md)) | Engine plant LOD support for temperate nature, dedicated female Rocketbox tactical avatars (`MarineF`/`OfficerF`/`MedicF`), and author-approved weapon attachments (red dot, scope, suppressor, foregrip, bipod) |
| 5.3 | `wiel-engine` + `wiel-rts` | **Picture-in-picture bodycam HUD** | Add secondary offscreen render target + textured HUD quad in `wiel-engine`; wire live mini bodycam screens in `src/game/gear.rs` |
| 5.4 | `wiel-engine` + `wiel-rts` | **Smooth map-editor terrain sculpting** | Add single-mesh vertex buffer update API in `wiel-engine` so editor brushes deform terrain interactively without rebuilding all meshes |
| 5.5 | `wiel-rts` | **Enclosed-space AI & `BIG CITY` interiors combat** | Extend closed-room senses (`HOLLOW STATION`) to `TOWN`, `BIG CITY`, and hives; allow hostiles to enter and climb floors in `BIG CITY` buildings; evaluate over-the-shoulder close-creature fade |
| 5.6 | `wiel-engine` + `wiel-rts` | **`WATER LAB` custom formulas & Phase 3.3 SoA parallelization** | Implement remaining author formulas (small-wave parallax, neon orbs, flat mirror, ice) and optimize `golden_surface`/`light_brake`; parallelize SoA zombie simulation loop for >2,000 entities |

---

## Working Rules & Release Protocol (Per Sprint)
1. **Always start & end sessions** by reading and updating [PENDING.md](../PENDING.md) and [LASTCONTEXT.md](../LASTCONTEXT.md).
2. **Engine changes** live in `../engine-test`, are tested locally via `--config "patch.'https://github.com/agustindiazcano/wiel-engine'.wiel_engine.path='../engine-test'"`, never commit a local-path `Cargo.lock`, and are merged + tagged (`v0.1.11`, `v0.1.12`, …) before merging the matching `wiel-rts` PR.
3. **Classic parity**: `TOASTER` and `PHOTOREAL (CLASSIC)` must stay visually and performance-identical across every sprint.
4. **English-only repository**: All code, comments, HUD text, docs, commits, and PRs remain in English.
