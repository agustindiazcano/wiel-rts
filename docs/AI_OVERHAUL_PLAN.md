# Enemy AI Overhaul Plan — Tactical Pathfinding, Reorganization, Breaching & Ambushes

> **Status**: Design approved and implemented across Phases 1–5.
> **Constraints**: Zero per-frame heap allocations (`game_p50 == 0` under `--features alloc-meter`), low-end PC friendly (`cpu_update_ms` flat or faster), all game-specific logic in `wiel-rts` (Rust + optional C17 SIMD).

---

## 1. Root Causes of Straightforward Enemy Behavior

Prior to this overhaul, enemies felt predictable and walked straight into gunfire due to five structural bottlenecks:
1. **Single unweighted BFS flow field (`src/game/nav.rs`)**: `Nav::prey` routed every hostile through the exact same shortest choke point with zero awareness of firing lanes, player view cones, or piles of dead packmates.
2. **Unchecked straight-line bypass (`Nav::clear`)**: In open ground, enemies ignored the flow field and ran straight down machine-gun lanes.
3. **Ignored gunfire suppression & reactive-only dodging (`src/game/zombie.rs`)**: Non-soldier hostiles skipped `suppress_near()`, and `dodge.rs` only triggered *after* surviving a bullet hit.
4. **Superficial flanking**: `Wits::Drone` had `flank() == 0.0`, and `Wits::Beast` only angled 34° in clear open ground—falling back to the single BFS choke around walls.
5. **Map-locked smart behaviors**: Vent/ceiling stalking (`zombie/lurk.rs`) was hardcoded to `HOLLOW STATION`, burrowing (`zombie/instinct.rs`) was hardcoded to `Worm` on `CHIMERA OUTBREAK`, and structure battering was fragmented between `world.built` and flat damage in `engineer.rs`.

---

## 2. Target Architecture: 3-Layer Zero-Alloc Hybrid

Instead of heavy per-agent GOAP or pointer-chasing Behavior Trees, `wiel-rts` uses a 3-layer data-oriented architecture inspired by *Half-Life 1* (Condition/Schedule AI), *Left 4 Dead* / *Alien: Isolation* (Dual-Brain Director), and *Killzone 2* (Utility scoring):

1. **Macro Layer (2–4 Hz) — `TacticalDirector` (`src/game/director.rs`)**:
   - Tracks a 32-entry fixed death ring buffer and up to 8 `Pack`s (`Probe -> Assault -> Stalled -> Regroup -> Adapted`).
   - Picks safe out-of-LOS rally points, splits rallied packs into **Anvil (30% frontal pressure)** + **Hammer (70% flank/ambush)**, and arbitrates Ambush Director tokens.
2. **Meso Layer (Staggered 2–5 Hz + Urgent Interrupts) — Half-Life 1 `u32` Condition Mask + Utility Schedules (`src/game/wits.rs`, `src/game/zombie.rs`)**:
   - Compact per-unit state in `Mind`: `cond: u32`, `schedule: ScheduleId`, `sched_step: u8`, `sched_timer: f32`, `flank_commit: f32`.
   - Interrupt bits (`UNDER_FIRE`, `IN_KILLZONE`, `ALLY_DIED_NEAR`, `WALL_AHEAD`, `PACK_REGROUPING`, `CAN_AMBUSH`, `EXPOSED_TO_GAZE`) trigger a fast zero-alloc Utility scorer over `Advance`, `PauseAndAssess`, `FlankCommit`, `FallBack`, `WaitForBreach`, and `SubsurfaceAmbush`, weighted by `Wits`.
3. **Micro Layer (60 Hz, SoA + AI LOD) — Weighted Flow Fields & Local Execution**:
   - Coarse 4 m `TacticalGrid` (`src/game/tactics_grid.rs`, ~21 KB L1/L2 resident) storing `fire_heat`, `death_heat`, and `sight_heat`.
   - Half-resolution 2 m Dial's Algorithm weighted flow fields (`prey_flank` and `prey_breach`) in `src/game/nav.rs` using fixed pre-allocated buckets ($O(V + C)$, 0 alloc).
   - Distance-based AI LOD (`<35 m` full 60 Hz, `35–80 m` 30 Hz / 2 Hz think, `>80 m` 10 Hz / 0.5 Hz think) and `SpatialGrid` replacements for $O(N^2)$ loops.

---

## 3. Phased Implementation Plan

### Phase 1 — Coarse `TacticalGrid`, Weighted Flanking Flow Field & $O(N^2)$ Fixes
- Add `src/game/tactics_grid.rs`: 4 m grid (`fire_heat`, `death_heat`, `sight_heat`), zero-alloc decay/diffusion, bullet-lane stamping, sight-cone stamping, death-heat stamping, and `line_threat()` sampling.
- Extend `src/game/nav.rs`: add Dial's Algorithm zero-alloc weighted `prey_flank` (2 m grid sampling `TacticalGrid`), gate `Nav::clear()` bypass on threat for `Beast`/`Tactical`, and add `wall_cost: Vec<u8>`.
- Fix $O(N^2)$ scans in `src/game/zombie.rs` (corpse feasting, alarm broadcast, suppression) using `SpatialGrid`, and enable non-soldier suppression reactions.

### Phase 2 — Half-Life 1 Condition Bitmask, Utility Schedules & AI LOD
- Add `ScheduleId`, `COND_*` bitmask constants, and utility scorer to `src/game/wits.rs`.
- Wire `PauseAndAssess` (visible stop, crouch/alert pause, re-evaluate), `FallBack` (negative threat gradient out of LOS), and `FlankCommit` (hysteresis lock to prevent oscillation) into `src/game/zombie.rs`.
- Enforce staggered `THINK_BUDGET` + 8-slot urgent interrupt ring + 3-tier distance AI LOD.

### Phase 3 — Pack `TacticalDirector` & Reorganization Under Heavy Losses
- Add `src/game/director.rs`: 32-entry death ring buffer, 8-slot `Pack` FSM (`Probe`, `Assault`, `Stalled`, `Regroup`, `Adapted`), attrition triggers (`>= 35%` loss in 8 s or `>= 4` deaths in 10 m radius in 6 s or `> 6 s` stalled), safe rally point search (`sight_heat == 0`), and Anvil (30%) + Hammer (70%) role assignment.
- Add `director info` sandbox console command.

### Phase 4 — Material-Aware Wall Breaching
- Populate `Nav::wall_cost` from `world.barriers` (by `OpeningKind` & state: window/wood/welded), `world.built` (`Wire`/`Fence`/`Wall`/`Gate`/`Bunker`), and destructible `Wood` props via `World::impact_material`.
- Add `prey_breach` weighted Dial's flow field in `nav.rs` and `breach_power` / `breach_dps_mult` per `ZombieKind`.
- Upgrade `src/game/engineer.rs` barrier battering to scale by `breach_power` and accumulate pack damage, and add `WaitForBreach` so light units hold in cover while Brutes/heavies punch through concrete.

### Phase 5 — Generalized Dead Space-Style Digging & Vent Ambushes
- Generalize burrowing (`zombie/instinct.rs`) beyond `CHIMERA` using a map-agnostic soft-ground check (`soil`, `sand`, `mud`, `snow`, `grass`, `biomass` vs. `concrete`, `asphalt`, `metal`, `bedrock`) for eligible burrowers (`Worm`, `Scarab`, `Lurker`, hive xenos).
- Generalize `VentGraph` (`World::vents`) so agile aliens can use map ambush holes/vents outside `HOLLOW STATION`.
- Enforce **Ambush Director fairness rules** in `director.rs`:
  - Exit `6–16 m` from prey, outside the player's forward 100° view cone and out of active `fire_heat`.
  - Mandatory `0.75–1.0 s` audio/visual telegraph (`Sign::Burst` / `Sign::Duct`) before surfacing.
  - Max 2 active ambushers + 7 s global cooldown; explosives force-surface and stun burrowed enemies.

---

## 4. Budget & Verification Targets
- **Memory**: ~450 KB static pre-allocated RAM total.
- **CPU**: `<= 0.20 ms/frame` net AI overhead on low-end x86_64 (flat or faster than baseline after $O(N^2)$ fixes and AI LOD).
- **Heap Allocations**: `game_p50 == 0` verified via `--features alloc-meter` and unit tests.
- **Verification**: Unit tests for all 5 phases + `cargo build --profile iter` + headless sandbox combat tour.
