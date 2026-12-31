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

## P0 measurements on the UHD 620 (2026-12-31)

Game 39cdc24 on b900877, local engine a744d05 based on v0.1.33. Windows, i5-8365U, 32 GB shared system RAM, Intel 31.0.101.2135 Vulkan, Balanced power plan, four physics threads including the caller. Release with bench-seed, default seed 0, fixed 16 ms simulation steps, no frame cap, audio off, empty maps, 1280 × 720. This measures headless throughput, excluding display presentation.

Run sandbox/bench_shared.txt in a fresh process three times. Each row gives the median of three run summaries with the FPS range. Each sample has 120 frames, or 360 on the short city crossing. A and B suffixes identify identical settings before and after a detail change in the same process. Each graphics comparison uses a frozen scene. The city jump row covers recovery after the first frame. It does not measure teleport latency. Cold startup and the initial block build are excluded from steady-state throughput.

Update, GPU, main GPU pass and percentiles are milliseconds. GPU timestamps arrive asynchronously. CPU and GPU overlap. WS is the resident snapshot before measurement. The frustum count tests fighting hostiles against body spheres and includes occluded actors. Active counts exclude wounded units and allies. The market starts with twelve allies, and the city has ten. The [trial data](PERFORMANCE_P0.csv) include instances, draw calls, per-run peak working set and logical write paths. The GPU column in the table sums pass times. In the CSV, total denotes this sum and gpu_mb is the renderer's memory estimate.

| Scenario | Active / frustum | FPS (range) | Update | GPU | Main | p50 | p95 | p99 | WS MiB | B/frame |
|---|---|---|---|---|---|---|---|---|---|---|
| Earth control | 0 / 0 | 74.1 (50.9–74.9) | 0.22 | 12.83 | 12.30 | 12.15 | 19.38 | 23.57 | 1353 | 62536 |
| Earth 100 | 100 / 38 | 81.4 (65.0–83.0) | 2.12 | 11.88 | 11.18 | 11.54 | 15.08 | 18.26 | 1353 | 79999 |
| Earth 500 | 500 / 161 | 54.9 (51.4–58.7) | 6.97 | 16.22 | 15.15 | 13.76 | 20.97 | 34.08 | 1354 | 153510 |
| Earth 1000 | 1000 / 368 | 60.8 (46.2–69.5) | 9.47 | 14.74 | 13.15 | 14.27 | 21.86 | 23.00 | 1227 | 237107 |
| Earth 2000 | 2000 / 719 | 52.5 (48.8–53.4) | 11.46 | 17.15 | 14.75 | 16.85 | 23.31 | 27.63 | 1236 | 404854 |
| Cluster 500 | 500 / 500 | 59.4 (49.2–83.1) | 4.56 | 16.16 | 14.06 | 15.36 | 24.48 | 27.48 | 1244 | 408457 |
| Frozen Toaster A | 500 / 500 | 62.4 (59.7–77.1) | 0.00 | 15.34 | 13.29 | 14.87 | 20.90 | 27.25 | 1244 | 405656 |
| Frozen Classic | 500 / 500 | 26.8 (19.8–46.3) | 0.00 | 36.15 | 32.53 | 31.49 | 46.65 | 59.41 | 1281 | 409240 |
| Frozen Toaster B | 500 / 500 | 51.7 (49.5–76.7) | 0.00 | 18.51 | 16.38 | 15.73 | 20.42 | 25.83 | 1283 | 405656 |
| Low shadows 1024 A | 500 / 500 | 23.1 (20.4–28.3) | 0.00 | 41.75 | 31.10 | 42.53 | 57.55 | 80.22 | 1446 | 407632 |
| Low shadows 2048 | 500 / 500 | 20.7 (19.3–20.8) | 0.00 | 46.68 | 35.60 | 46.63 | 60.57 | 89.33 | 1478 | 407632 |
| Low shadows 1024 B | 500 / 500 | 15.2 (14.3–24.4) | 0.00 | 63.53 | 50.18 | 52.90 | 69.63 | 469.81 | 1478 | 407632 |
| Town market | 120 / 52 | 26.5 (16.7–32.1) | 5.82 | 36.75 | 35.57 | 31.89 | 45.26 | 398.35 | 1411 | 419549 |
| Empty stationary | 0 / 0 | 76.5 (42.2–156.3) | 0.76 | 10.75 | 10.27 | 8.05 | 22.11 | 64.28 | 1441 | 134304 |
| Empty cross | 0 / 0 | 97.6 (70.0–150.7) | 0.50 | 9.64 | 9.09 | 8.43 | 14.01 | 19.74 | 1441 | 135746 |
| Empty jump | 0 / 0 | 153.4 (129.7–188.7) | 0.50 | 6.34 | 5.80 | 6.47 | 7.91 | 9.23 | 1441 | 128828 |
| City stationary | 0 / 0 | 112.9 (87.1–130.9) | 2.23 | 8.65 | 8.05 | 8.89 | 10.39 | 12.44 | 1444 | 148293 |
| City cross | 0 / 0 | 101.8 (73.7–103.9) | 2.58 | 9.50 | 8.91 | 8.54 | 12.06 | 14.03 | 1444 | 150149 |
| City jump | 0 / 0 | 187.2 (118.9–195.3) | 1.01 | 5.09 | 4.65 | 5.22 | 6.30 | 7.63 | 1444 | 128678 |

The profiling binary used local counters and inactive experimental switches. The game PR keeps the published tag. With engine PR #81 and upload-meter enabled locally, drain uploads::take() before the window and after each submitted frame. B/frame sums payload lengths for the staging belt and explicit buffer and texture writes. This excludes mapped initialization, GPU copies, driver overhead and physical bandwidth. The experimental build reserves extra scratch for queue and buffer comparisons even with switches off. Treat memory numbers as profiling-build observations. The crowd job counter includes the frame that closes the timing window.

The sandbox spawn command bypasses wave pacing. Regular waves add up to four per frame, subject to map rules. Fortress and Normandy limit additional soldiers to 32 and the open-wave size is capped at 110. These are separate from simulation capacity. No caps changed.

Allocation control with the iter alloc-meter build and sandbox/allocs.txt covered 2,400 frames. All six medians were zero. Game maxima in Toaster / Classic were 10 / 223 on Earth, 7 / 2 on Big City and 0 / 0 on Town. Engine and wgpu allocations are counted separately. Zero median does not establish zero allocations on every frame.

The legacy squad, big_maps and bigcity scripts also ran in release, but overlapped compilation. Exclude those numbers from acceptance. On the long crossing all ten worst frames reported loading=false, with up to 590 ms in submit. Rerun without compilation before attributing the stalls. A short run cannot establish sustained capacity, energy use or performance on discrete GPUs.

**Decision.** In the three short dispersed trials, 2,000 was the highest count tested under 33.33 ms p95 (23.31, 28.25 and 21.90 ms). No nonzero count stayed within 16.67 ms p95 on all repeats. The market main pass consumed a median 35.57 ms against 5.82 ms for CPU update. Investigate the main pass before predicting benefits from CPU scheduling. Shadow resolution alone did not reliably meet either budget. The repeated 1024 control drifted materially. Peak working set ranged from 1,475 to 1,513 MiB. This is a baseline with no claimed speedup.

## P1 visibility trial (2026-12-31)

Same profiling build as P0. Twelve allies and 120 infected at the market entrance, 56 hostile spheres in view, 30 warmup frames and 180 timed frames. Repeated the same map and seed in ABBAAB order. A used the existing closest-hit implementation. B returned early in World::seen after finding a live obstruction in each group of colliders. World::in_sight still requires the nearest surface kind. Weapons and the recovery path for moved colliders stayed unchanged.

| Variant | FPS range | CPU update ms | GPU ms | p95 / p99 ms | WS MiB | B/frame | Survivors |
|---|---|---|---|---|---|---|---|
| A | 23.3–36.9 | 4.542 | 38.00 | 43.67 / 306.00 | 1261 | 444574 | 106, 100, 100 |
| B | 26.0–35.3 | 4.575 | 34.39 | 37.56 / 240.63 | 1261 | 446289 | 108, 96, 101 |

Reject B. CPU time did not improve consistently. Even control repetitions ended with different survivors, so the FPS and GPU differences cannot establish a benefit. The main pass still accounts for most GPU time. Before further AI experiments, isolate map resets and compare targets and paths frame by frame. Nav::field already caches flow fields by destination. No additional cache was introduced without movement and invalidation coverage.

## P2 fresh-view streaming (2026-12-31)

PR #173 uses a preallocated min-priority queue only for fresh views. All three initial views loaded 59 blocks and 2,479 pieces with one shadow redraw. Median streaming time fell from 5.623 to 2.830 ms. Ordinary updates retain the original selection and stage budget.

The local P0 release build alternated full scans and a heap in ABBAAB order on EMPTY CITY, with no squad or hostiles. At the same initial location the scan took 4.678, 5.623 and 7.531 ms. The queue took 2.479, 2.830 and 3.566 ms. This is City::stream time, excluding map generation and presentation. The gain is 2.793 ms (49.7%) on the median fresh view. Queue storage reserves one 16-byte entry per block on this machine, about 21.4 KiB including the surrounding ring. Lower block indices win equal distances.

The following medians describe the broader experimental switch including ordinary updates. Times are in ms. The crossing covers 720 frames. The jump window starts after the first frame.

| Route | Selector | FPS range | CPU update | GPU | p95 / p99 | WS MiB | B/frame |
|---|---|---|---|---|---|---|---|
| Crossing | Scan | 71.4–134.9 | 0.338 | 9.72 | 16.81 / 28.85 | 1256 | 9926 |
| Crossing | Queue | 55.3–146.4 | 0.268 | 7.69 | 11.31 / 13.54 | 1253 | 9926 |
| Jump recovery | Scan | 75.9–146.9 | 0.283 | 11.21 | 10.50 / 19.69 | 1255 | 7056 |
| Jump recovery | Queue | 75.7–160.8 | 0.260 | 9.73 | 9.35 / 195.64 | 1254 | 7039 |

Reject queueing every frame. The jump tail regressed and crossing FPS ranges overlap. The retained code leaves slot eviction, taken vehicles, shadows, the six stages and speculative work unchanged. It rebuilds the queue after eviction on each fresh view and uses the existing linear scan on all timed calls. The ordering test checks equal priorities against stable sorting and verifies capacity. Existing traversal tests exercise repeated fresh views, eviction and memory stability.

## P3 creature uploads (2026-12-31)

Reject the creature buffer cache. It saved 32,000 B/frame when frozen, with matching captures. Moving crowds showed little saving and worse p95. Keep the optional engine counters.

Local engine a744d05 with a temporary buffer mirror. Each near, far and shadow group was compared byte for byte. A single write spanned the first and last changed groups. Buffer growth invalidated history and forced a full refresh. The control wrote the full buffer and cleared history. Both variants reserved mirror capacity. The 500-enemy scene had all 500 spheres in view and no HUD. ABBAAB order, 180 frames per window, three repetitions each. Peak process WS was 1,358 MiB.

| Scene | Write policy | FPS (range) | CPU update ms | GPU ms | p95 / p99 ms | WS MiB | B/frame |
|---|---|---|---|---|---|---|---|
| Frozen | Full | 47.5 (45.9–69.5) | 0 | 20.54 | 25.63 / 216.39 | 1226 | 47096 |
| Frozen | Cached | 62.1 (38.7–73.4) | 0 | 15.39 | 25.71 / 40.07 | 1226 | 15096 |
| Moving | Full | 73.0 (35.5–73.3) | 5.18 | 13.44 | 17.55 / 19.32 | 1226 | 47176 |
| Moving | Cached | 64.0 (34.7–64.1) | 6.54 | 15.12 | 22.74 / 27.32 | 1226 | 47118 |

Frozen screenshots matched byte for byte. No reliable pacing improvement met the acceptance rule. The frozen path skipped one staging call. The main GPU pass remains the larger cost. Since the candidate failed the moving control, it was removed before testing more buffer classes or shipping any retained mirror.

## P4 dynamic crowd batches (2026-12-31)

Keep static partitions for the tested crowd. The fastest dynamic batch still spent 399 µs in the range kernel against 375 µs for static dispatch. Dense heaps bypassed this kernel entirely.

A temporary local engine variant built the grid once and handed out disjoint aligned ranges via an atomic counter. The serial path below 256 remained in place. A targeted 1,031-unit parity test compared all five output arrays against serial results with static dispatch and batches of 8, 16, 32, 64 and 128. All matched. Dispatch timing excludes grid construction and includes the closing update.

Three 120-frame repeats per variant at four threads, with 1,000 active hostiles, 364 in the frustum at entry and 369 at exit. The four variants ran in forward, reverse and mixed order in one process. Each sent 243,901 B/frame with 1,227 MiB resident. Process peak was 1,358 MiB.

| Dispatch | Kernel µs | FPS (range) | Update ms | GPU ms | p95 / p99 ms |
|---|---|---|---|---|---|
| Static | 375 | 85.3 (80.4–90.0) | 5.79 | 11.37 | 14.45 / 15.01 |
| 32 | 447 | 79.1 (78.3–79.6) | 6.96 | 11.82 | 15.40 / 18.55 |
| 64 | 399 | 82.3 (73.4–87.2) | 6.36 | 11.75 | 14.36 / 15.51 |
| 128 | 407 | 77.3 (58.3–80.4) | 6.74 | 12.63 | 15.53 / 17.70 |

The second workload used four groups of 250 infected. With bodies off the ground the game follows its heap-aware physics path. The measured parallel call count was zero in all twelve windows. Those FPS differences cannot be attributed to the scheduler. Per-worker finish times and an uneven workload that actually enters the kernel remain open. No evidence yet justifies adding stealing queues.

## P5 crowd concurrency (2026-12-31)

No adaptive policy retained. The short fixed sweep favored one thread for total frame pacing. Four threads finished the range kernel faster. The sustained controller trial did not isolate a repeatable whole-frame gain. The shipped worker policy stays unchanged.

### Fixed sweep

1,000 active hostiles on Earth with 364 in the frustum, Toaster, 120 frames per window. Three repeats in one process in forward, reverse and mixed order. All sent 243,901 B/frame with 1,228 MiB resident and 1,359 MiB peak process WS. Only the separation range worker count changed. One thread ran the entire range after the same grid build.

| Threads including caller | FPS (range) | Kernel µs | CPU update ms | GPU ms | p95 / p99 ms |
|---|---|---|---|---|---|
| 1 | 92.6 (85.6–106.0) | 824 | 6.46 | 10.45 | 12.27 / 14.01 |
| 2 | 89.2 (84.9–90.6) | 585 | 6.56 | 10.73 | 14.19 / 15.60 |
| 3 | 86.2 (83.0–88.5) | 481 | 6.74 | 11.07 | 14.02 / 15.70 |
| 4 | 84.0 (81.6–84.7) | 443 | 7.10 | 11.32 | 15.24 / 16.78 |

### Warm runs

After warmup, alternate fixed one-thread and adaptive ranges in ABBAAB order. Each block includes at least 50 timed seconds. Each workload runs for over five measured minutes across both policies. Reset hostiles between 240-frame windows. Fight with 18 allies on Earth or move from the same starting point with 500 hostiles on Big City. Report medians of window statistics, including medians of window percentiles. Duration is estimated from frame counts and rounded FPS. For travel this measures repeated short crossings. State outside the wave, such as accumulated rewards, persists. This is a policy screen, not a deterministic replay.

An external sandbox driver averaged the last three adaptive windows of update and GPU time. Above a 15% difference it added one thread if CPU update took longer or removed one if GPU time was higher. Start at four, clamp to one through four, wait three windows between adjustments. Changes apply between jobs. This driver exercises only crowd range dispatch.

| Scene | Policy | Timed s | Changes | Active / frustum | FPS | CPU ms | GPU ms | p95 ms | p99 ms | WS MiB | B/frame |
|---|---|---|---|---|---|---|---|---|---|---|---|
| combat | fixed | 160.2 | 0 | 1000 / 358 | 58.30 | 9.98 | 15.93 | 20.66 | 154.34 | 1206 | 396286 |
| combat | adaptive | 157.6 | 3 | 1000 / 359 | 53.60 | 10.65 | 17.03 | 24.70 | 45.79 | 1206 | 396622 |
| travel | fixed | 154.4 | 0 | 500 / 8 | 93.25 | 5.23 | 9.32 | 15.54 | 20.77 | 1172 | 153016 |
| travel | adaptive | 152.8 | 3 | 500 / 8 | 85.10 | 5.80 | 9.88 | 16.88 | 31.61 | 1172 | 153390 |

The controller stepped down from four threads to one in each workload and stayed there. Travel p95 and p99 worsened. Combat p99 improved but p95 and median throughput worsened. Differences after convergence include run-to-run noise. No basis for changing the default or claiming energy savings. The next target is the main render pass, particularly on TOWN.
