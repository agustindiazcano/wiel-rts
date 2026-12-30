# AI Training Maps & Playstyle-Driven Behavior Plan

> **Status**: Planned (not yet implemented).
> **Repository boundary**: All training maps, menu flows, telemetry recording, faction schemas, offline analyzers, and runtime AI logic live in **`wiel-rts`**. **`wiel-engine`** stays game-agnostic (only optional generic debug overlays, if ever needed, would go to the engine).
> **Constraints**: Zero per-frame heap allocations (`game_p50 == 0` under `--features alloc-meter`), deterministic simulation, low-end PC friendly (`cpu_update_ms` within budget), and built on top of the existing 3-layer AI architecture (`src/game/tactics_grid.rs`, `src/game/director.rs`, `src/game/wits.rs`, `src/game/squad.rs`, `src/game/drill.rs`).

---

## 1. Goal & 3-Level Progressive Architecture

Build a player-driven AI training workflow accessible from the main menu so gameplay sessions recorded on dedicated training maps can be used to **analyze tactics**, **calibrate Utility AI profiles**, and **train lightweight imitation models** across all four factions (**Zombies**, **Aliens**, **Chimeras**, and **Humans**).

The three levels share one recording format and form a single progressive pipeline:

```mermaid
flowchart TD
    M["Main Menu (src/game/menu.rs)<br/>Button: AI TRAINING"] --> S["Training Selector<br/>Map + Faction + Mode + Active Profile"]
    S --> R["Zero-Alloc Telemetry Recorder<br/>Pre-allocated ring buffer -> .wrec / .jsonl"]
    R --> L1["Level 1: Offline Analyzer<br/>Spatial heatmaps + Playstyle diagnostics"]
    L1 --> L2["Level 2: Profile Calibrator<br/>Utility AI & Director weights per faction"]
    L1 --> L3["Level 3: Hybrid Behavioral Cloning<br/>Compact GBDT / MLP -> static Rust weights"]
    L2 --> RT["Runtime AI (wiel-rts)<br/>TacticalDirector + Wits/Utility + Squad AI"]
    L3 --> RT
    RT --> V["Validation<br/>AI vs AI + CPU budget + Action agreement"]
```

### Two Session Modes
1. **Imitation Mode (*Play AS the faction*)**: The player commands Humans, Zombies, Aliens, or Chimeras directly; recorded decisions teach that faction to replicate the player's tactics.
2. **Counter-Tactic Mode (*Play AGAINST the faction*)**: The player plays their usual faction against the AI; telemetry captures repeated player habits and high-impact AI responses so counter-behaviors can be tuned against real play.

---

## 2. Main Menu Entry & Training Maps

Add an **`AI TRAINING`** entry to the main menu (`src/game/menu.rs`, alongside `MAP EDITOR` and `3D STUDIO`) opening a dedicated session selector:
- **Training Map**: focused short scenarios plus one multi-front macro map.
- **Faction**: `Humans`, `Zombies`, `Aliens`, or `Chimeras`.
- **Mode**: `Imitate` (play as) or `Counter-Tactic` (play against).
- **Active Profile**: `Default`, calibrated profile (Level 2), or hybrid model (Level 3).
- **In-session UX**: recording indicator in HUD, quick restart, and post-session summary (saved file path + key tactical stats).

### Planned Training Maps
1. **Human Squads vs. Human Squads** *(Pilot / MVP map)*: symmetric tactical squad combat designed to validate the full recording -> analysis -> calibration -> AI-vs-AI loop first. Focuses on directional cover usage (`cover.rs`), suppression, bounding overwatch (`squad/follow.rs`), crossfire flanking, target priority, and early tactical withdrawal.
2. **Bottleneck (Bridge / Choke Point)**: tests horde saturation and breach coordination (Zombies) against layered defense (Humans).
3. **Open Field with Cover & Elevation**: tests firing ranges, crossfire, tactical retreat (Humans), and high-mobility flanking (Aliens).
4. **Urban / Close-Quarters**: tests short sightlines, room clearing (`entry.rs`), ambushes, and line-breaking (Chimeras and Aliens).
5. **Macro / Multi-Front Control**: includes reinforcements/economy and 2–3 simultaneous fronts to capture strategic posture, reinforcement allocation, and retreat-vs-hold trade-offs.

> **Cross-map generalization rule**: Every recorded event stores two views:
> - **Absolute map coordinates `(x, z)`** — used only for spatial heatmaps and visual review of that training map.
> - **Context-relative tactical features** (distance to threat, flank angle, local force ratio, directional cover, suppression, elevation, `TacticalGrid` heat, match phase) — used by Levels 2 and 3 so learned behaviors generalize to any map in `wiel-rts`.

---

## 3. Faction-Specific Behavior & Feature Design

Each faction defines its own state features and action vocabulary so recorded data reinforces distinct faction identities rather than making every faction fight the same way:

| Faction | Tactical Identity | Primary Decision Granularity | Key Recorded Features | Target Behaviors & Actions |
|---|---|---|---|---|
| **Humans** (`allies.rs`, `squad.rs`, enemy riflemen) | Tactical doctrine, combined arms, self-preservation, macro | Squad + combined arms + economy | Directional cover quality, suppression level, local force ratio, weapon effective range, squad health/veterancy, reinforcement state | Cover selection, suppression + bounding flank, early tactical retreat, focus fire, combined infantry/vehicle/support timing |
| **Zombies** (`zombie.rs`: Shambler, Runner, Brute) | Horde pressure, encirclement, attrition, breach sacrifice | Swarm flow / pack waves | Horde density, noise/fire/death heat (`TacticalGrid`), choke width, defender concentration, special/Brute availability | Multi-axis saturation, staggered waves, anvil-and-hammer surrounds (`director.rs`), Brute breach openings (`prey_breach`) |
| **Aliens** (`xeno_drop.rs`, `stalker.rs`, `zombie/lurk.rs`) | Asymmetry, mobility, ambushes, caste synergy | Mobile strike packs + ambushers | Sightline exposure (`sight_heat`), flank angle, target isolation, ceiling/vent/burrow access, cooldowns | Hit-and-run probes, isolating stragglers, blind-spot ambushes, avoiding even frontal trades, coordinated pounces |
| **Chimeras** (`chimera.rs`, `amoeba.rs`: Amalgam, Sower, Harpy, Lurker) | Elite hybrids, line breaking, high-value targeting, adaptability | Elite unit / small pack risk management | Target value (HVT), concentrated incoming threat, health/phase state, leap/charge reach, safe disengagement routes | Priority target hunting, close-terrain ambushes, formation breaking, disengaging to recover/regroup and re-entering |

---

## 4. Phased Implementation Roadmap

### Phase 0 — Telemetry Schema & Zero-Alloc Recorder
- Define a compact `TacticalEvent` record:
  - **Session header**: `map_id`, `player_faction`, `enemy_faction`, `mode` (`imitate | counter`), `seed`, `schema_version`, `outcome`.
  - **Context snapshot** (emitted on player orders and periodic tactical ticks): global macro features + local group features (composition, average HP, cover/suppression, enemy threat in 3 radii, `TacticalGrid` heat samples, relative approach angle, terrain type).
  - **Labeled action**: normalized order/intent (`Move`, `Attack`, `Flank`, `Retreat`, `HoldCover`, `FocusTarget`, `UseAbility`, `Breach`, `Reinforce`) plus relative parameters.
- Implement a pre-allocated ring buffer in `wiel-rts` with batched disk flushes (`.jsonl` for human inspection during development, compact binary `.wrec` for bulk recording), preserving `game_p50 == 0` under `--features alloc-meter`.

### Phase 1 — Level 1: Menu Entry, Pilot Map (`Human Squads vs. Human Squads`), Heatmaps & Style Reports
- Add the `AI TRAINING` button to `src/game/menu.rs` with the map/faction/mode/profile selector.
- Build the **Human Squads vs. Human Squads** training map first as the end-to-end pilot, followed by the remaining four training maps (Bottleneck, Open Field, Urban, Macro).
- Add an offline CLI analyzer (`tools/ai-analyzer`) that reads recorded sessions and produces:
  - Per-faction spatial heatmaps (advance corridors, ambush pockets, defensive anchors, casualty zones).
  - Readable playstyle summaries (engagement distance, flank ratio, retreat HP threshold, target priorities, push cadence) to guide manual tuning as well as automated fitting.

### Phase 2 — Level 2: Calibrated Utility AI & Faction Profiles
- Expose tunable `FactionProfile` parameter sets over the existing 3-layer AI stack (`TacticalDirector` macro posture, `Wits`/`ScheduleId` and `squad.rs` utility scoring, and micro execution).
- Define distinct `FactionProfile` schemas for Humans, Zombies, Aliens, and Chimeras, stored as versioned data files (e.g., `profiles/humans_<name>.json`).
- Add an offline profile fitter (`tools/ai-fit`) that tunes `FactionProfile` weights against recorded sessions (logistic/gradient or evolutionary optimization with train/validation splits).
- Validate in headless AI-vs-AI skirmishes (`drill.rs` / sandbox tours) comparing default vs. calibrated profiles on both training maps and standard campaign maps.

### Phase 3 — Level 3: Lightweight Hybrid Behavioral Cloning (ML)
- Train compact offline models once enough sessions exist per faction (30–50+ matches or hundreds of labeled engagements).
- **Hybrid architecture (safe against out-of-distribution drift)**:
  - The learned model predicts **high-level tactical intent** (or a bounded residual adjustment over Level 2 utility scores); navigation, cover placement, and micro remain deterministic Rust systems.
  - Low-confidence predictions fall back cleanly to the calibrated Level 2 `FactionProfile`.
- **Low-end PC inference targets**:
  - **Preferred**: offline-trained GBDT (LightGBM/XGBoost) exported to flat static tables or generated pure-Rust decision functions (`O(trees * depth)`, zero heap, deterministic).
  - **Alternative**: compact `f32` MLP (e.g., `32 -> 32 -> K`) with embedded static weights and pure-Rust inference (no external ML runtime).
- Support a lightweight **DAgger loop**: play against the trained clone, record corrective sessions where it misbehaves, and re-fit/re-train.

---

## 5. Performance & Verification Targets

- **Zero hot-loop allocations**: `game_p50 == 0` with recording active and with calibrated/ML AI enabled (`--features alloc-meter`).
- **Recording overhead**: `< 0.20 ms/frame` amortized during training sessions.
- **Runtime AI budget**: staggered per-squad evaluation matching existing `THINK_BUDGET` and 3-tier AI LOD; Level 3 inference `< 5 us` per tactical decision.
- **Quality metrics**:
  - Level 1: 0 dropped events, verified schema round-trips.
  - Level 2: top-1 / top-2 action agreement on held-out sessions + measurable win-rate / survivability deltas in deterministic seeded AI-vs-AI runs.
  - Level 3: agreement improvement over Level 2 without regressions, oscillation loops, or map-specific overfitting on unseen maps.
