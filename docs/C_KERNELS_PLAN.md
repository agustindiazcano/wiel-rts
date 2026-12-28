# C17 Physics Lab & Spatial Crowd AI Kernels — Engineering Plan

> **Status**: Phases 0–2 done in the labs (2026-12-27); Phases 3–4 planned  
> **Scope**: Master priority plan for **C17 / C++ / ISPC + Wide SIMD** batch kernels across `wiel-rts` and `wiel-engine`, with **C17 Physics & Water in `PHYSICS LAB` / `WATER LAB`** as the hands-on proving ground: if it flies in the labs, promote it into main gameplay maps.  
> **Repository boundary**: Engine-level graphics kernels (Priorities 1, 2, 5) belong in `wiel-engine` per `AGENTS.md`. Game-side physics, BVH4 raycasts, and crowd kernels (Priorities 3, 4, 6) live behind the Cargo feature `c-kernels` of `wiel-rts`, on by default since 2026-12-27, so the pure-Rust path stays intact for live A/B comparison and fallback; generic modules can graduate to `wiel-engine` once proven.

---

## 0. Master Priority Matrix (C / C++ / ISPC vs. Rust)

Ordered by expected real-world ROI on target hardware (Intel UHD 620 iGPU + discrete GPUs):

| Priority | Subsystem & Repo | Recommendation | Why / Expected Gain |
|---|---|---|---|
| **1 (Highest ROI)** | **Texture Compression & Transcoding** (`wiel-engine`: `src/textures.rs`) | Integrate **C++/ISPC** (`ispc_texcomp` / `bc7enc_rdo` / `basis_universal`) + upload **native BC3/BC7/BC5** directly to GPU | Phase 3 targets 1K–2K PBR BC7/BC5 bakes. Pure Rust encoding is too slow, and decoding `hd_pack.wtx` BC3 to RGBA8 on CPU currently wastes **4× VRAM & texture bandwidth** on Intel UHD 620. |
| **2 (High ROI on iGPU)** | **CPU Assist / Occlusion Culling** (`wiel-engine`: `src/occlusion.rs`) | **C++ AVX2** (Intel `MaskedOcclusionCulling`) or **ISPC** 8×4 tile masked rasterizer *(for iGPUs; pair with Two-Pass Hi-Z compute culling in WGSL on modern GPUs)* | Replaces the current 96×54 scalar depth grid (`+0.34–0.44 ms` CPU for `0–0.11 ms` GPU saved) with a single batched SIMD pass per frame so CPU Assist delivers real frame-time savings on `BIG CITY` and `TOWN`. |
| **3 (High ROI)** | **Batched LOS, Ballistics & Visibility** (`wiel-rts`: `senses.rs`, `ballistics.rs`, `cover.rs`) | **C17 AVX2 or ISPC** kernel over a static **BVH4 / BVH8** | Divergent raycasts are the #1 workload where ISPC/SIMD wins (**2×–5×**). Collect all frame rays into one flat buffer → 1 FFI call → hit/LOS bitmask. |
| **4 (Proving Ground → Main Game)** | **Physics & Water** (`wiel-rts`: `src/game/lab/solver.rs`, `water.rs`) | **Build in C17 + Wide SIMD** and test live in `PHYSICS LAB` & `WATER LAB` (with live Rust vs C17 toggle). **If it flies, integrate into main gameplay maps.** | Proves C17 SoA + Wide SIMD + graph coloring + TGS Soft/AVBD + BVH4 static boxes + SIMD water/buoyancy on real lab tests. If it hits `< 3 ms/step` at 2,400 bodies and `< 1.0 cm` stability, unlocks real physics (debris, crates, grenades, water buoyancy, knockback) across the game. |
| **5 (Already In Place)** | **Geometry, LODs & Meshlets** (`wiel-engine`: `src/mesh/optimize.rs`) | Keep **C++ `meshoptimizer`** FFI and extend with **`clusterlod.h`** Continuous Cluster LOD + quantized vertex pulling | FFI bridge (`meshopt`) is already proven; adding cluster LODs + quantized vertices cuts iGPU DRAM bandwidth 2×–4×. |
| **6 (Benchmarked Choice)** | **Crowd Separation & Flow Fields** (`wiel-rts`: `zombie.rs`, `nav.rs`) | **C17 fused 2D CSR SIMD sweep** + bit-packed BFS/HPA\* + **AI LOD** (benchmarked against pure Rust `pulp`/`wide` + `rayon` to keep whichever wins cleanly) | Already SoA + CSR; fuses 3 grid sweeps (`sep`, `pack_near`, heavy meat-shield) into 1 pass and targets **2,000–5,000+ hostiles** (`cpu_update_ms < 2 ms`, Phase 3.3). |
| **7 (NEVER in C)** | **Tactical AI, Maps, Editor, UI, Orchestration** (`squad.rs`, `wits.rs`, `stalker.rs`, `entry.rs`, `allies/`, `menu.rs`, `editor.rs`) | **100% Rust** | Branch-heavy, stateful game rules. Porting to C yields ~0% FPS while introducing memory/UB risk and hurting refactor velocity. |

---

## 0.1 Results of Phases 0–2 (2026-12-27, branch `feat/c17-physics-lab`)

i5-8365U + UHD 620, Windows 11, MSVC, release binary of the game. Median ms per 1/60 s step; both backends step in turns (`side_by_side` in `lab/solver.rs`), second of two rounds that agree within 3% on the ratio.

| Scene | Rust | C17 (AVX2) | Faster | Target |
|---|---|---|---|---|
| 1,000 balls falling | 1.411 | 0.364 | 3.9× | ≥ 2.5× ✅ |
| 1,000 balls in a heap, awake | 4.510 | 1.588 | 2.8× | ≥ 2.5× ✅ |
| 2,400 balls in a heap, awake | 12.677 | 4.346 | 2.9× | < 3 ms ❌ |
| 55 crates awake | 1.386 | 0.347 | 4.0× | ≥ 2.5× ✅ |
| 300 crates (2,400 spheres) awake | 7.024 | 1.115 | 6.3× | < 3 ms ✅ |
| Water, 500 floating bodies: standard / golden / sapito | 3.109 / 3.079 / 2.977 | 0.579 / 0.556 / 0.541 | 5.4–5.5× | ≥ 3× ✅ |

- 2,400 balls spread on flat ground, all awake: 2.281 ms (p99 2.671) with C17; 6.668 ms (p99 7.031) with Rust, in another run.
- Ball pyramid, ten seconds: the apex moves 0.16 cm with C17, with and without sleep. With Rust, 1.82 cm with sleep, and it falls apart without it. Crates: 0.11 cm against 0.5 cm.
- At rest the C17 step has a fixed cost: 0.018 ms with 100 balls, about 0.01 ms more than Rust.
- **`WATER LAB` does not reach 60 FPS, and no solver can make it**: at 1920x1009 it gives 26–27 FPS in TOASTER and 22–24 in PHOTOREAL with either backend. `cpu_update_ms` falls from 3.3 to 0.8, but the frame takes 37 to 45 ms and nearly all of it is drawing the water.
- Baselines for Phase 3 (`crowd_cost`): update of 500 / 2,000 / 5,000 hostiles, 0.638 / 2.826 / 7.128 ms; one 288×288 flow field, 0.869 ms.

**Stress** (`stress_side_by_side`, second of two rounds, 180 steps, everything awake; optimized build of the solver outside the game):

| Scene | Rust | C17 (p99) | Faster |
|---|---|---|---|
| 5,000 balls in a heap | 38.55 | 13.29 (27.92) | 2.9× |
| 10,000 balls in a heap | 83.57 | 30.87 (66.31) | 2.7× |
| 4,000 balls, two clouds that crash at 15 m/s each | 15.74 | 3.97 (8.71) | 4.0× |
| 1,000 crates (8,000 spheres) stacked | 37.46 | 4.84 (10.40) | 7.7× |
| 2,000 balls, a blast every half second | 11.16 | 3.69 (7.98) | 3.0× |
| 300 crates, a blast every half second | 10.13 | 1.98 (4.35) | 5.1× |

Not comparable yet: thousands of hostiles (only Rust exists; Phase 3) and ragdolls (milestone 2). Each brings its own side by side: 500 / 2,000 / 5,000 hostiles, and 24 to 200 ragdolls in a blast.

**Go/no-go: go for the physics**, with real scenes well under 2,400 bodies pressing on each other. The frame rate of `WATER LAB` is work for the shaders of `wiel-engine`.

**Ragdolls** (`ragdolls_side_by_side` in `ragdoll.rs`, second of two rounds, 360 steps of 1/60 s, a blast every half second and everybody moving; `iter` build). Rust goes one body at a time and C17 eight:

| Ragdolls | Rust (p99) | C17 (p99) | Faster |
|---|---|---|---|
| 24 | 0.288 ms (0.323) | 0.102 ms (0.125) | 2.8× |
| 96 | 1.148 ms (1.284) | 0.309 ms (0.363) | 3.7× |
| 200 | 2.449 ms (2.875) | 0.600 ms (0.713) | 4.1× |
| 1,000 | 11.861 ms (13.293) | 2.691 ms (3.336) | 4.4× |

With the ground carried by each body (2026-12-28, same test on a busier PC, so only the last column compares): 24, 0.514 / 0.172 ms, 3.0×; 96, 1.760 / 0.522, 3.4×; 200, 2.880 / 0.776, 3.7×; 1,000, 12.626 / 3.276, 3.9×.

**On by default since 2026-12-27.** Both labs start in C17 and `M` goes back to Rust. It asks nobody for new tools: `meshopt`, in the engine, already needed the same compiler. `cargo build --no-default-features --features cpu-assist` leaves the game without C kernels, and what is built on them (the ragdolls of milestone 2) will not exist there.

How it differs from the plan:
- **TGS Soft, not a port of XPBD** (four small steps, soft contacts, impulses that last between steps). A crate is one rigid body with eight spheres at its corners, instead of 28 distance bones.
- The grid is of columns (64×64), not 3D: visiting empty cells cost more than comparing heights eight at a time.
- The kernels are `csrc/phys/*.h`, included by one file that is compiled three times (plain C, SSE2, AVX2) and chosen by CPUID.

Limits: the inertia of a box is one number, exact for cubes and approximate for flat boxes; boxes only touch each other by their corner spheres; `Solver::trace` is still a linear search in Rust; results repeat on one machine and instruction set, not between them.

---

## 1. Guiding Principles (Rust ↔ C Architecture Rules)

1. **Coarse-grained batched FFI only** — Never cross `extern "C"` per entity, per bone, or per ray. Pass flat `#[repr(C)]` Structure-of-Arrays (SoA) buffers **once per tick / substep** (cost ~3 ns per call amortized over 100–500 µs of SIMD work).
2. **Algorithm + Wide SIMD > Language** — Both `rustc` and `clang`/`gcc` compile via LLVM/native optimizers. The target speedup (2×–6×) comes from **flat memory layouts, explicit wide SIMD (4-wide SSE2/NEON, 8-wide AVX2), graph coloring, static BVH4, and eliminating scalar pointer chasing**—not from translating idiomatic Rust line-by-line into scalar C.
3. **Keep all gameplay & tactical AI in Rust** — `squad.rs`, `wits.rs`, `stalker.rs`, `pounce.rs`, `cocoon.rs`, `entry.rs`, `allies/rescue.rs`, weapons, inventory, and UI stay **100% Rust**. C only owns dense numeric/spatial batch kernels.
4. **Live A/B verification** — Every C kernel must pass the existing Rust unit tests and support live switching (`Rust` vs `C17`) so frame times (`mean`, `p99`) and determinism can be compared directly inside the labs and headless benchmarks.

---

## 2. What Goes Into the C17 Physics Kernel (`PHYSICS LAB` & `WATER LAB`)

Currently [`src/game/lab/solver.rs`](../src/game/lab/solver.rs) implements Agustin Diaz-Cano's unified XPBD solver in pure scalar Rust (zero-alloc SoA, 2,400 sphere capacity, 3 substeps × 5 passes, 8,192-slot linked-list spatial hash). Known pain points tracked in [`PENDING.md`](../PENDING.md):
- The ball pyramid shifts **1.8 cm** (goal: **< 1.0 cm**) and collapses without sleep.
- Awake 8-corner crates (28 distance bones each) are expensive.
- Static box collisions (`scene.boxes`) currently scan **every box per awake body per pass** ($O(N \times M)$).
- `WATER LAB` drops to **15–27 FPS** on laptop hardware; floating bodies never sleep.

### Complete Scope of the C17 Physics Subsystem (`csrc/phys/`)

| Module | What It Covers | Why C17 + SIMD Helps Here |
|---|---|---|
| **1. Gravity, Force Fields & Integration** (`phys_integrate.c`) | Uniform gravity (`GAME` / `MOON` / `ZERO`), air drag, **orbital gravity wells** (`Well`, `CHAMBER`: `strength / (d + SATURATION)`), explosion blasts (`blast`), bullet impulses (`shove`), semi-implicit position prediction, velocity & angular velocity derivation (`vel = (pos - from) / h`), quaternion spin update. | Pure contiguous float arrays (`px[], py[], pz[], vx[], vy[], vz[]`): processes 8 spheres per AVX2 instruction with zero bounds checks. |
| **2. Broadphase Collision Detection** (`phys_broadphase.c`) | Replaces the scalar linked-list spatial hash (`head`/`next` pointer chasing) with a **flat CSR counting-sort 3D spatial grid** (mirroring `wiel_engine::spatial::SpatialGrid` in 3D) + awake-only candidate pair generation (`find_pairs`) with conservative `PAIR_MARGIN`. | Eliminates cache misses from linked-list traversal; linear memory writes + predictable branchless candidate filtering. |
| **3. Dynamic Collisions & Constraint Solver** (`phys_solve.c`) | - **Sphere-sphere contacts** (`solve_pairs`): compliance `1 / (k * h^2)`, accumulated Coulomb friction (`Grip`), rolling resistance, and post-substep restitution (`give_back_bounces`).<br>- **Crate rigid-body constraints** (`solve_bones`, 28 bones per crate): **graph-colored** into independent batches (Box2D v3 / AVBD pattern) so 8 non-overlapping constraints solve simultaneously in AVX2.<br>- **Stability upgrade**: evaluate **TGS Soft** (Box2D v3) and **AVBD** (*Augmented Vertex Block Descent*, SIGGRAPH 2025) to hit the `< 1.0 cm` pyramid stability target even with sleep OFF. | Explicit wide SIMD (packing 4–8 independent colored constraints per vector) yields ~2×–3× over scalar Gauss-Seidel (as proven by Box2D v3). |
| **4. Static World Collisions** (`phys_static.c`) | - **Static AABB boxes** (`scene.boxes`): build a **4-wide SIMD BVH4** once on `reset()` instead of looping over all boxes.<br>- **Terrain heightfield**: pre-sample a flat bilinear height+normal grid patch for the lab arena (avoiding Rust function-pointer callbacks `scene.height(x, z)` 5× per body per substep!).<br>- **Arena walls** (`±half`) & **Walker capsule** (`walker_push`). | Cuts static collision cost from $O(N \times M)$ + Rust callback overhead to $O(N \log_4 M)$ pure SIMD in-L1/L2 cache. |
| **5. Water, Waves & Buoyancy** (`phys_water.c`) | SIMD evaluation of **JONSWAP** and **Diaz-Cano Golden / Sapito** wave spectra (`MAX_WAVES` evaluated 8 bodies at a time in AVX2), whirlpool vortex velocity + **geyser** launch, Archimedes displaced volume + added-mass inertia (`swim`), hydrodynamic drag, and **calm-water sleep/damping thresholds**. | Directly targets the `WATER LAB` 15–27 FPS bottleneck where per-body trig (`sin`/`cos`) wave sampling and non-sleeping floaters dominate CPU time. |
| **6. Sleeping, Islands & Raycasts** (`phys_sleep.c`, `phys_query.c`) | Support-loss wakeup (`wake_the_unsupported`), sleep timers (`fall_asleep`), and **BVH4-accelerated `trace(origin, dir, range)`** against balls & crate OBBs (plus batch raycast entrypoint for future game ballistics). | Replaces O(N) linear ray scan in `Solver::trace` and keeps sleeping piles near 0 ms. |

### Optional Next Evolution (Phase 1.5 — True Rigid Boxes vs. 8-Sphere Proxies)
- Benchmark 8-sphere / 28-bone crates (keeping 100% behavioral parity with the original TypeScript solver) against native **rigid OBB / Box-Box SAT + Box-Sphere contacts** in C17. Native OBBs reduce 8 bodies + 28 bones per crate down to **1 body + 1 quaternion**, cutting crate-pyramid memory and solver work by ~6×–8×.

---

## 3. Spatial Crowd AI & Batched Visibility Kernels (`csrc/crowd/`)

Currently [`src/game/zombie.rs`](../src/game/zombie.rs) uses a clean SoA layout with `wiel_engine::spatial::SpatialGrid` (64×64 CSR grid). For 300 hostiles it runs in ~0.2–2.7 ms, but scaling to **2,000–10,000+ hostiles** (`PENDING.md` Phase 3.3), denser `BIG CITY` traffic/pedestrians, and full closed-room senses across `TOWN` / `BIG CITY` / hives exposes three dense spatial bottlenecks ideal for C17 SIMD batch kernels:

| Module | Replaces / Accelerates | Batch Input → Output (1 FFI call/tick) |
|---|---|---|
| **1. Crowd Separation & Spatial Neighbors** (`crowd_sep.c`) | `ZombieManager::update` separation & pile loop ([`zombie.rs`](../src/game/zombie.rs)), plus `crowd.rs` pedestrians. | **In:** `pos_x[], pos_z[], lift[], radius[], flags[]` + 2D CSR grid (`offsets[], sorted_ids[]`) + cap of 8–16 closest neighbors per agent.<br>**Out:** `sep_x[], sep_z[]`, `pack_near_count[]`, `nearest_heavy_idx[]`, `pile_contact[]`.<br>**Bonus:** Fold pack-regrouping (`pack_near`) and heavy meat-shield lookup (`kind.is_heavy()`) into the **same single CSR neighborhood sweep** instead of 3 separate grid traversals per hostile! |
| **2. Fast Flow-Field & Dynamic Cost Map** (`crowd_nav.c`) | `Nav::flood` ([`nav.rs`](../src/game/nav.rs)) on 288×288 `BIG CITY` windows & multi-floor `TOWN`. | **In:** `blocked_bits[]` (1 bit/cell instead of 1 byte/cell → 8× smaller, fits in L1 cache!), dynamic cost layer (doors, barricades, vehicles), seed cells.<br>**Out:** `dist[u16]` + precomputed quantized 2D flow vectors (`flow_x[i8], flow_z[i8]`).<br>**Next step:** **HPA\*** portal graph across blocks/stairs + **progressive lazy flow tiles** so opening/welding a door only updates affected tiles. |
| **3. Batched LOS, Senses & Ballistics BVH4** (`crowd_bvh4.c`) | Repeated per-unit `world.in_sight(...)` / `World::near(...)` checks in `senses.rs`, `cover.rs`, `zombie.rs`, `ballistics.rs`. | **Build once per map (or dirty block):** Static **4-wide SIMD BVH4** over map AABBs (`colliders` + `overhead` + active `barriers`).<br>**Per-tick batch query:** Pass flat array of `(ox, oy, oz, dx, dy, dz, max_t)` rays → returns bitmask of occluded/clear LOS + closest hit `(t, collider_id)`. |
| **4. Multi-Core Chunking & AI LOD** (Rust orchestrator + C kernels) | `PENDING.md` Phase 3.3 (>2,000 hostiles). | **AI LOD:** Hostiles > 45 m from player/squad skip tactical cover/pounce/feast logic in Rust and run **only** the batched C flow-field + SIMD separation kernel. Partition buffers across worker threads with zero locks. |

---

## 4. Build, FFI & Safety Integration Plan

### Directory Layout
```text
wiel-rts/
├── build.rs                 # Compiles csrc/*.c via `cc` crate when the feature `c-kernels` is on (default)
├── csrc/
│   ├── wiel_kernels.h       # Single flat C17 public ABI header (mirrors Rust #[repr(C)] structs)
│   ├── simd.h               # Portable SIMD helpers (AVX2 / SSE2 / NEON / scalar fallback)
│   ├── phys/
│   │   ├── phys_world.c     # State arena, init/reset, step orchestration
│   │   ├── phys_integrate.c # Gravity, wells, drag, blasts, velocity/spin update
│   │   ├── phys_broadphase.c# 3D CSR grid + pair generation
│   │   ├── phys_solve.c     # Graph-colored bones, XPBD/TGS Soft/AVBD contacts, friction, bounce
│   │   ├── phys_static.c    # BVH4 static boxes, bilinear heightfield, walls, walker
│   │   └── phys_water.c     # SIMD JONSWAP / Golden / Sapito waves, whirlpool, buoyancy, geyser
│   └── crowd/
│       ├── crowd_sep.c      # 2D CSR + wide-SIMD separation, pack-count & heavy-shield sweep
│       ├── crowd_nav.c      # Bit-packed BFS/Eikonal flow fields + flow gradients
│       └── crowd_bvh4.c     # 4-wide SIMD AABB BVH4 for batched LOS / ballistics / cover
└── src/game/
    ├── kernels.rs           # Safe Rust wrapper around `extern "C"` (compiled out when feature is off)
    └── lab/
        ├── solver.rs        # Keeps pure-Rust reference solver + optional C backend delegation
        └── mod.rs           # Live toggle (`Rust` vs `C17`) + HUD timing readout
```

### Compiler Flags & Portability
- Add optional build dependency `cc = "1"` in `Cargo.toml`, gated by the feature `c-kernels`. It was off until CI verified it with MSVC on Windows and GCC on Linux; now it is on by default.
- Compile C17 with:
  - **MSVC (`cl.exe`)**: `/std:c17 /O2 /fp:fast` (with runtime CPUID dispatch or separate `/arch:AVX2` translation unit so older CPUs without AVX2 fall back safely to SSE2).
  - **GCC / Clang**: `-std=c17 -O3 -fno-math-errno -fno-trapping-math` (+ target-specific AVX2/NEON dispatch via `__attribute__((target("avx2,fma")))` or split compilation units).
- **Zero dynamic allocations inside `step()`**: C receives or pre-allocates a single contiguous arena sized to `capacity` on `phys_create(capacity)`.
- **Determinism mode**: Keep strict IEEE-754 order option (`-fno-fast-math` / `/fp:precise` flag) for deterministic replay tests (`a_big_mess_stays_finite_inside_the_walls_and_repeats`), and measure `/fp:fast` / FMA separately.

---

## 5. Phased Execution & Validation Roadmap

### Phase 0 — Scaffolding & Baseline Benchmarks (1–2 days)
- [x] Run and record current pure-Rust baselines in `--release`:
  - `cargo test --release lab_cost -- --ignored --nocapture` (100 / 300 / 1,000 balls, 55 awake crates).
  - Add a `water_lab_cost` ignored benchmark (full basin with JONSWAP, Golden, and Sapito styles, 500 floating bodies).
  - Add a `crowd_cost` ignored benchmark (500 / 2,000 / 5,000 hostiles separation + 288×288 flow-field flood).
- [x] Add `c-kernels` feature flag, `build.rs` (`cc`), `csrc/wiel_kernels.h`, and `src/game/kernels.rs` with a trivial smoke-test kernel to verify Windows MSVC + Linux builds.

### Phase 1 — C17 Physics Core in `PHYSICS LAB` (3–5 days)
- [x] Port `Solver` state to flat SoA `#[repr(C)]` arrays (`px, py, pz` split for direct SIMD loads rather than interleaved `Vec3` AoS).
- [x] Implement `phys_integrate.c` (gravity, wells, drag, blasts, impulses), `phys_broadphase.c` (3D CSR grid), `phys_solve.c` (XPBD parity first), `phys_static.c` (BVH4 static boxes + pre-sampled bilinear heightfield + walls + walker), and `phys_sleep.c`.
- [x] Wire live backend toggle in `PHYSICS LAB` (key + console `M`, `lab backend rust|c17`) showing `SOLVER RUST / C17` and live `step_ms` in the lab HUD.
- [x] **Gate:** All 12 existing tests in `src/game/lab/solver.rs` pass identically on the C17 backend.

### Phase 2 — Wide SIMD, Graph Coloring & Stability Upgrades (3–5 days)
- [x] Add **persistent graph coloring** for crate bones and contact pairs + **8-wide AVX2 / 4-wide SSE2** constraint solver (`phys_solve.c`).
- [x] Prototype **TGS Soft / AVBD** contact pass to solve the `PENDING.md` pyramid drift issue (**goal: ball pyramid apex shift < 1.0 cm**, and holds stably even with sleep OFF).
- [x] Implement `phys_water.c` (SIMD wave spectrum sampling for Standard/Golden/Sapito + whirlpool + geyser + calm-water damping/sleep) and verify in `WATER LAB`.
- [x] **Gate:** Measure `lab_cost` and `water_lab_cost` in `--release`:
  - Target: **≥ 2.5× faster** on 1,000 balls and 55 awake crates.
  - Target: **≥ 3× faster** on `WATER LAB` floating stress test.
  - Target: Smooth 60+ FPS with **2,400 active bodies** within the 12 ms `BUDGET_MS` (aiming for < 3 ms/step). Met on flat ground and with crates; 4.3 ms with 2,400 balls in one heap.

### Phase 3 — Spatial Crowd AI & Batched Raycast Kernels (4–6 days)
- [ ] Implement `csrc/crowd/crowd_sep.c`: fused 2D CSR separation + `pack_near` + nearest heavy meat-shield in one SIMD pass per tick, exposed behind `c-kernels` toggle (`console`: `crowd_kernel rust|c`).
- [ ] Implement `csrc/crowd/crowd_nav.c`: bit-packed `blocked` grid + ring-buffer BFS flow field + precomputed flow direction table (and benchmark against `Nav::flood` on `BIG CITY` 288×288 windows).
- [ ] Implement `csrc/crowd/crowd_bvh4.c`: build 4-wide SIMD BVH4 from static world colliders (`World::colliders()`) and batch `senses.rs` / `cover.rs` LOS queries.
- [ ] Add **AI LOD** tiering in `zombie.rs` (>45 m distant hostiles use pure batched flow + C SIMD separation).
- [ ] **Gate:** Measure `crowd_cost` and `sandbox/bench_squad.txt` in `--release`:
  - Target: **2,000+ hostiles** with `cpu_update_ms < 2.0 ms` (Phase 3.3 goal in `PENDING.md`).
  - Target: All existing squad, senses, stealth, and `BIG CITY` navigation tests pass with zero regressions.

### Phase 4 — Graduation to Main Game & `wiel-engine` Graphics Kernels
- [ ] **Main-Game Physics Integration (Go/No-Go from Phase 2)** — see full gameplay specifications in [docs/GAMEPLAY_SYSTEMS_PLAN.md](GAMEPLAY_SYSTEMS_PLAN.md): if the C17 solver flies in the enlarged 5-zone `PHYSICS LAB` & `WATER LAB` (`< 3 ms/step` at 2,400 bodies, `< 1.0 cm` pyramid stability, 60+ FPS in `WATER LAB`), wire it into main gameplay maps:
  - **C17 XPBD Ragdolls**: 12–24 active ragdolls × 11 particles / 10 bones + angular limits + bake-and-sleep to 13 `Mat4` poses, woken by blasts or dragging (`bodies.rs`).
  - **Modular Building Destruction & Structural Collapse**: subdivided `Piece` panels (`town.rs`), C17 BFS support graph (`struct_graph.c`), circular pool of 64–128 physical debris chunks, and $O(1)$ BVH4 `active_mask` clearing for live ballistics/LOS/cover/navigation updates.
  - **Half-Life Object Grabbing, Charged Throws & Stack-Climbing**: spring/PD grab for any prop (cans, stones, crates, furniture, bodies), strength-charged throws, kinetic damage by hardness/mass, and climbable object stacks (with anti-prop-fly exclusion) + Shop/XP-gated `perks.rs`.
  - **Systemic Fire & Tree/Wood Consumption**: wind-driven propagation using BVH4 firebreaks (`fire.rs`), charring/collapse of burning wood & trees, and water extinction.
  - Shared static **BVH4** for physics collisions, firebreaks, and game ballistics/LOS (`ballistics.rs`, `senses.rs`, `cover.rs`).
- [ ] **Engine-Side C/C++/ISPC Graphics Kernels (track in `wiel-engine`)**:
  - **Priority 1 (`textures.rs`)**: Upload native **BC3/BC7/BC5** blocks directly to `wgpu` (no CPU RGBA8 decode for `hd_pack.wtx`) and integrate `ispc_texcomp` / `bc7enc_rdo` / `basis_universal` for Phase 3 1K–2K procedural PBR bakes.
  - **Priority 2 (`occlusion.rs`)**: Replace 96×54 scalar `CPU Assist` with Intel `MaskedOcclusionCulling` (C++ AVX2) or ISPC 8×4 masked tile rasterizer for Intel UHD 620.
  - **Priority 5 (`mesh/optimize.rs`)**: Extend existing `meshoptimizer` FFI with `clusterlod.h` Continuous Cluster LOD and quantized vertex formats.
- [ ] Move generic, game-agnostic C17 kernels (`bvh4`, `csr_crowd`, `phys`) into `wiel-engine` following the repository rule in `AGENTS.md`.
