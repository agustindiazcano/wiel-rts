# Performance architecture and rollout

Keep Rust and C17. Borrow scheduling and buffering ideas from [bgrep's worker design](https://github.com/anomalyco/blood/blob/a6ed474eb5e6d3d59badd15c9c70f49265c159a8/apps/bgrep/walk/workers.blood). No language migration, Blood dependency or toolchain change is planned. Its file sizes and thread limits do not define suitable game settings.

## Current architecture

| System | Existing behavior | Where to look |
|---|---|---|
| Simulation | Contiguous data, reusable scratch buffers, SIMD kernels and a persistent worker pool. The game caches the default thread count. Engine v0.1.33 partitions parallel ranges statically and runs crowd batches below 256 elements serially. | Game `src/game/mod.rs`, `src/game/zombie.rs`. Engine `crates/wiel_physics/src/{pool,ffi}.rs` |
| Scene queries | BVH4 provides both boolean occlusion and closest-hit batches. Check collider coverage before substituting either path. | Engine `crates/wiel_physics/src/bvh.rs`, [physics measurements](PHYSICS.md) |
| BIG CITY | A 31 × 31 grid uses reusable slots and six furnishing stages. Ordinary updates check a 700 µs budget between stages. Fresh views bypass this limit. The next incomplete block is selected by scanning the grid again. | Game `src/game/world/bigcity.rs`, `City::stream` |
| Rendering | Packed instances, geometry reuse and culling reduce traffic. Audit the pinned engine before extending existing memory work. | [Memory plan](MEMORY_AND_VRAM_PLAN.md), [graphics](GRAPHICS.md) |

Reusable scheduling, upload and query primitives belong in **wiel-engine**. Game-specific selection, invalidation rules, workloads and scripts belong in **wiel-rts**. Test local engine patches using [AGENTS.md](../AGENTS.md). Keep the tagged dependency for published game builds.

## P0 — Establish the baseline

Use the i5-8365U, UHD 620 and 32 GiB of shared system RAM as the first test machine. Record the game revision, engine tag, driver, power mode and actual worker count. Use release builds, an empty maps directory, 1280 × 720, fixed camera paths, matching settings and identical simulation inputs. Warm up before timing. Record cold loads separately.

| Question | Experiment | Primary measure |
|---|---|---|
| How many units can fight? | Start from `sandbox/bench_squad.txt`. Add repeatable dispersed and clustered waves, including a TOWN doorway. Sweep supported counts, log actual living, active and visible units, and hold losses and spawn rules constant. | Highest sustained active count at p95 frame times of 16.67 ms and 33.33 ms, reported separately |
| What makes traversal hitch? | Run `sandbox/bench_bigcity.txt`. Add a stationary control, a fast crossing and a camera jump. Compare BIG CITY and EMPTY CITY on the same route. | p99 frame time, worst loading frame, blocks pending and time to complete a fresh view |
| Can the same battle run faster or at higher detail? | Replay the same unit counts and camera path at fixed resolution and quality. Then increase one graphics setting at a time while holding the frame budget fixed. | FPS and p95 frame time at equal quality, then highest tested quality within budget |
| Does visible detail dominate? | Use `sandbox/bench_big_maps.txt` and a fixed view with more visible buildings or units at constant active count. | GPU pass times, visible instances and bytes uploaded per frame |

Use `--novsync --mute --gpu-timing` for profiling. Alternate variants within one process for GPU timings since clocks fluctuate. Add temporary instrumentation where counters or switches are missing. Repeat at least three paired runs and report variability. Record CPU update, total frame p50/p95/p99, GPU time and peak memory separately. Run `sandbox/allocs.txt` on an alloc-meter build and retain `game_p50=0`. Check allocation spikes too.

## Experiments

After P0, start with the measured bottleneck. P1 through P4 can be evaluated independently. Keep one variable per comparison.

### P1 — Reduce work per active unit

Audit `senses.rs`, `squad.rs` and `nav.rs`. Use boolean early exits for pure visibility checks only when layers, dynamic obstacles and endpoint rules match. Preserve closest hits for weapons. Test navigation reuse separately, keyed by destination, movement constraints and affected world revisions. Invalidate on relevant door, breach or obstacle changes. Compare visibility, targets and paths against the original during a replay. Measure CPU time and query counts per active unit.

### P2 — Bound city streaming work

In `City::stream`, gather eligible blocks once per update into preallocated storage. Compare a min-heap with the current scan for one and many missing blocks. Keep the same distance function and index tie-breaks. Recompute priorities when the view changes. Preserve slot reserves, stage progress, shadows, taken vehicles and fresh-view completeness. Cap speculative work by free slots and measured time. Check for missing buildings and stalls after teleports. Keep the simpler scan if the queue loses on typical routes.

### P3 — Reduce shared-memory traffic

Instrument bytes and calls per upload class in the engine. Identify unchanged data sent repeatedly. Test persistent buffers and merged dirty ranges against full uploads. Fall back to full writes for fragmented updates or invalidated buffers. Compare static views, traffic and moving crowds. Verify captures after camera movement, map switches and buffer recreation. Accept only if total frame pacing improves without stale data or excessive retained memory.

### P4 — Balance uneven physics work

Measure per-worker completion times in the engine pool. Compare static ranges against workers claiming aligned batches from a shared counter. Sweep batch sizes and retain the serial path for small jobs. Try per-worker queues with stealing only if imbalance remains. Keep static SIMD ranges for uniform work. Use immutable inputs, disjoint outputs and unchanged per-unit reduction order. Require bitwise parity with the serial reference for existing deterministic kernels. Compare dense choke points with evenly distributed crowds.

### P5 — Adapt concurrency under sustained load

After P4, benchmark fixed counts of 1, 2, 3 and 4 threads including the caller. Compare the best fixed configuration with a controller using rolling frame times, a dead band and a cooldown between changes. Change only between jobs. Test sustained combat and travel for at least five minutes each after warm-up. Disable adaptation during deterministic benchmarks except when testing it. Keep the fixed policy if adaptation oscillates or fails to beat it consistently.

### P6 — Record capacity and decisions

For each phase report revision, scenario, baseline, variant, active and visible counts, CPU/GPU times, p95/p99, peak memory, correctness evidence and keep/revert decision in this document. Require a repeatable gain beyond baseline variation without a material regression in control scenes. Update [PENDING.md](../PENDING.md) and [LASTCONTEXT.md](../LASTCONTEXT.md).

Report simulation capacity, visible density and traversable area separately. A larger world with the same visible radius can still increase grid scans, navigation cost and residency. Test larger grids at constant local density before claiming map-size gains. Changing spawn caps or map dimensions is a separate gameplay decision. The 10,000-body results in [PHYSICS.md](PHYSICS.md) exclude the cost of running and drawing a full battle.
