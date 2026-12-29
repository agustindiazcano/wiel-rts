# Memory & VRAM Optimization Plan — Wiel RTS & Wiel Engine

> **Purpose**: Actionable, prioritized plan for CPU RAM, GPU VRAM, and memory-bandwidth optimization in Rust + `wgpu` across **`wiel-engine`** and **`wiel-rts`**.
> **Repo boundary (`AGENTS.md`)**: Reusable GPU texture compression, transient render-target pooling, GPU culling, and `MemoryBudget` primitives live in **`wiel-engine`** (versioned by git tag). Per-frame simulation scratch arenas, lazy map residency, and upload lifecycle live in **`wiel-rts`**.
> **Related plans**: [docs/GRAPHICS_ROADMAP.md](GRAPHICS_ROADMAP.md), [docs/C_KERNELS_PLAN.md](C_KERNELS_PLAN.md), [docs/EXECUTION_PLAN.md](EXECUTION_PLAN.md).

---

## 1. Executive Summary & Engineering Principles

1. **Free RAM does not increase FPS.** Reducing total RAM just to shrink a Task Manager number can *hurt* frame pacing if it evicts useful caches and forces repeated streaming or regeneration.
2. **What actually improves performance and stability in Wiel RTS**:
   - **GPU VRAM & memory bandwidth** (especially on integrated UMA GPUs like **Intel UHD 620**, where CPU and GPU share the same DDR4/DDR5 pool and bandwidth).
   - **CPU cache locality & flat allocation behavior** (eliminating per-frame heap churn and fragmentation so frame times stay smooth).
   - **Strict memory bounds & zero leaks** on 4–8 GB UMA machines (preventing WDDM paging/stalls when switching maps or traversing `BIG CITY`), while still letting 16–32 GB machines cache aggressively via `MemoryBudget`.
3. **Why language-level RAM tricks do not fix VRAM**:
   - Recent headline Rust-vs-new-language desktop rewrites (e.g., *Blood Hex* dropping from 125.4 MB / 187.2 MB startup RAM to ~25.6 MB / 22.1 MB) achieve ~90%+ of their reduction by **architectural slimming** (dropping cross-platform `wgpu` UI layers, `tokio` thread pools, ONNX runtimes, and 38 linked system libraries), not LLVM codegen magic.
   - `wiel-rts` already has a minimal Rust dependency footprint (no `tokio`, no webview/GPU-UI bloat, `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`), compact GPU structs (`20 B` vertices, `56 B` instances, `GeometryArena`, `StagingBelt`), and a ~7 MB `BIG CITY` world layout.
   - Language-level memory models (such as generational references) provide **0% VRAM reduction** because GPU resources live in driver-managed heaps (textures, render targets, geometry/staging buffers), not the CPU heap.
   - The genuinely transferable techniques worth adopting directly in Rust are **per-frame scratch arenas**, **lazy residency + immediate post-upload CPU buffer release**, and **SOTA GPU memory/bandwidth techniques** (`BC7`/`BC5` native upload, transient render-target pooling, and GPU-driven culling).

---

## 2. Priority Roadmap

```mermaid
flowchart LR
    M1["Phase M1<br/>Native BC7/BC5 Upload &<br/>Post-Upload CPU Drop"] --> M2["Phase M2<br/>Transient Render-Target<br/>Pool in wgpu"]
    M2 --> M3["Phase M3<br/>Per-Frame CPU Scratch<br/>Arenas & Leak Audit"]
    M3 --> M4["Phase M4<br/>Lazy GPU Residency &<br/>UMA Eviction Guardrails"]
    M4 --> M5["Phase M5<br/>Hi-Z GPU Culling &<br/>Monomorphization Audit"]
```

---

### Phase M1 — Native `BC7`/`BC5` Texture Upload & Immediate CPU Staging Drop (Highest ROI)

**Problem**: Today, 512×512 PBR material layers (and the optional `WTX1` HD pack) are decoded to uncompressed `RGBA8` (`32 bpp`) before GPU upload. On Intel UHD 620 UMA, this wastes **4× VRAM and 4× DDR texture bandwidth** and keeps unnecessary CPU staging memory around.

| Repo | Action | Target |
|---|---|---|
| `wiel-engine` | Enable `wgpu::Features::TEXTURE_COMPRESSION_BC` when supported by the adapter (universal on desktop Vulkan/DX12 including Intel UHD 620), with automatic `RGBA8` fallback only on adapters lacking BC support. | `src/renderer.rs`, `src/textures.rs` |
| `wiel-engine` | Upload `BC7` (albedo/ORM) and `BC5` (2-channel tangent normals) directly to `D2Array` without CPU RGBA8 expansion; support `WTX2` 1K–2K packs and offline/cached compression of procedural layers (aligned with `C_KERNELS_PLAN.md` P1). | `src/textures.rs` |
| `wiel-engine` / `wiel-rts` | Drop temporary CPU-side decoded image/mesh staging buffers immediately after `queue.write_texture` / `StagingBelt::finish` so UMA systems never hold duplicate CPU + GPU copies of texture arrays. | `src/textures.rs`, `src/game/textures.rs` |

**Exit criteria**:
- **4× lower texture VRAM** for `512×512` layers (or `1024×1024` layers at the same VRAM footprint as old `512×512` RGBA8).
- Measurable GPU frame-time improvement in `sandbox/bench_graphics.txt` on Intel UHD 620 with HD textures enabled.
- Bit-identical classic `TOASTER` fallback when `TEXTURE_COMPRESSION_BC` is unavailable.

---

### Phase M2 — Transient Render-Target Pool & Format Discipline (`wgpu` Aliasing Equivalent)

**Problem**: As `GRAPHICS_ROADMAP.md` Phases 2–4 add velocity vectors, SSILVB AO/GI, SVGF history, Nubis3 volumetric clouds, and froxel fog, allocating a dedicated permanent `wgpu::Texture` per intermediate pass inflates render-target VRAM on UMA and 2–4 GB discrete GPUs. Raw Vulkan/DX12 heap aliasing (`vkBindImageMemory` / `CreatePlacedResource`) is not exposed by `wgpu`.

| Repo | Action | Target |
|---|---|---|
| `wiel-engine` | Implement a descriptor-keyed **Transient Texture Pool** keyed by `(width, height, format, usage, mip_count)` with frame-liveness tracking. Non-overlapping passes (e.g., AO blur temp, bloom mip scratch, shadow/SSR temp) borrow and return pooled textures within the same frame. | `src/post.rs`, `src/renderer.rs` |
| `wiel-engine` | Enforce strict compact formats across all passes: `Rg11b10Ufloat` for HDR color, `Depth16Unorm` for shadows where precision allows, `Rg16Float` for screen-space velocity, and half/quarter-res buffers for AO/GI/volumetrics. | `src/post.rs`, `src/quality.rs` |
| `wiel-engine` | Destroy/recreate pooled textures cleanly on resize or preset change (e.g., dropping `OVERDRIVE`/GI/cloud targets immediately when switching down to `LOW` or `TOASTER`). | `src/post.rs`, `src/memory.rs` |

**Exit criteria**:
- **30–50% reduction** in intermediate post-processing render-target VRAM on `MEDIUM`..`ULTRA` vs. per-pass dedicated allocations.
- Zero stale high-preset render targets left resident after switching from `ULTRA`/`OVERDRIVE` back to `TOASTER` or `LOW`.

---

### Phase M3 — Per-Frame CPU Scratch Arenas & Allocation Hygiene (`wiel-rts`)

**Problem**: Even when total CPU RAM is small, per-frame temporary `Vec` allocations across culling, squad tactics, navigation, traffic, and HUD submission fragment the allocator and create sporadic frame-time spikes on long sessions.

| Repo | Action | Target |
|---|---|---|
| `wiel-rts` | Introduce a reusable per-frame scratch arena (`bumpalo` or a dedicated `FrameScratch` struct holding pre-reserved cleared `Vec`s) reset in `O(1)` at the start of every simulation/render tick. | `src/game/mod.rs`, `src/game/squad.rs`, `src/game/nav.rs`, `src/game/tactics.rs` |
| `wiel-rts` | Audit hot per-frame paths (`Game::update`, `Game::render`, `ZombieManager::update`, `City` visible-block queries) to ensure zero steady-state heap allocations per frame during normal combat. | `src/game/*.rs` |
| `wiel-rts` | Keep CPU-side mesh construction buffers (`MeshBuilder` temporary vectors) scoped to load/build time so they are freed immediately once uploaded into `GeometryArena`. | `src/game/models.rs`, `src/game/workshop.rs` |

**Exit criteria**:
- Flat RSS / working-set curve over a 10-minute headless combat soak (`sandbox/bench_squad.txt` + `sandbox/bench_bigcity.txt`) with no monotonic heap growth.
- Tighter p99 CPU frame time (`cpu_update_ms`) on crowded maps (`BIG CITY`, `EARTH` with 300+ hostiles).

---

### Phase M4 — Lazy GPU Residency, `MemoryBudget` Eviction & UMA Guardrails

**Problem**: On 16–32 GB machines, caching aggressively eliminates streaming stutters. On 4–8 GB UMA laptops, retaining cold map/block GPU buffers across map switches or long `BIG CITY` traversals risks WDDM paging spikes.

| Repo | Action | Target |
|---|---|---|
| `wiel-engine` | Expose live GPU/process memory telemetry in `MemoryBudget` (current pooled RT bytes, texture bytes, geometry arena bytes, and OS available RAM via `GlobalMemoryStatusEx`) and surface it in the `GRAPHICS` menu HUD and `console.rs` `stats` output. | `src/memory.rs`, `src/game/graphics.rs`, `src/game/console.rs` |
| `wiel-rts` | Ensure map transitions (`Game::load_map`) explicitly release previous map dynamic GPU buffers, interior caches, and audio/particle scratch before allocating the next map. | `src/game/mod.rs`, `src/game/world/bigcity.rs` |
| `wiel-rts` | Wire `MemoryBudget` low-memory eviction thresholds for cold `BIG CITY` block/interior caches on `<= 8 GB` UMA systems while preserving full residency on `>= 16 GB` systems. | `src/game/world/bigcity.rs`, `src/game/world/open.rs`, `src/game/highrise.rs` |

**Exit criteria**:
- Automated headless map-cycling soak test (cycling through `BIG CITY`, `TOWN`, `OMAHA BEACH`, `HOLLOW STATION`, `THE VAULT` × 3 rounds) returns to baseline RAM/VRAM within ±5% (verifying zero map-switch leaks).
- Smooth traversal in `sandbox/bench_bigcity.txt` without WDDM paging stalls.

---

### Phase M5 — GPU-Driven Culling & Binary / Monomorphization Hygiene

**Problem**: Dense maps (`BIG CITY`, `TOWN`) still upload and shade occluded instances every frame, and unchecked Rust generic monomorphization can inflate compile times and cold `.text` pages as new systems land.

| Repo | Action | Target |
|---|---|---|
| `wiel-engine` | Land Two-Pass Hi-Z GPU occlusion culling with `multi_draw_indexed_indirect` (already tracked in `GRAPHICS_ROADMAP.md` Phase 3) to slash per-frame instance upload bandwidth and overdraw. | `src/renderer.rs`, `src/shaders/` |
| `wiel-rts` | Run a periodic `cargo-bloat --release --crates` and `cargo-llvm-lines` audit; replace unnecessary monomorphization on cold paths (UI, menus, serialization, map setup) with concrete types or `&dyn` where it improves compile speed and binary size without touching hot loops. | `src/game/menu.rs`, `src/game/editor/`, `src/game/custom.rs` |

**Exit criteria**:
- Measurable instance-upload and GPU draw-time reduction in `BIG CITY` and `TOWN` via Hi-Z culling.
- Documented `cargo-bloat` baseline in `LASTCONTEXT.md` to prevent silent dependency or binary regressions.

**Binary audit (2026-12-27, commit `761a598`, MSVC, `release`)**: nothing to fix.

- `wiel_rts.exe` is 81.1 MiB: 70.0 MiB are embedded assets and constants (`.rdata`) and 11.0 MiB are code (`.text`).
- Code by crate: `wiel_rts` 6.7 MiB (61.0 %), `std` 1.1 MiB (9.6 %), `naga` 946 KiB (8.4 %), `wgpu_hal` 414 KiB (3.7 %),
  `wiel_engine` 365 KiB (3.2 %), `wgpu_core` 325 KiB (2.9 %), `serde_core` 181 KiB (1.6 %). No other passes 126 KiB.
- Largest functions: `Game::render` 374 KiB, `World::generate` 246 KiB, `gltf_json` validation 101 KiB,
  `ZombieManager::update` 96 KiB. All with one copy: they are big because of what gets inlined, not because of generics.
- `cargo llvm-lines`: 2,905,321 lines in 47,329 functions. The menu has 7,009 (0.2 %), the editor 37,885 (1.3 %) and the
  made maps 15,460 (0.5 %), and their largest functions have a single copy. The generic function with the most lines is
  `MeshBuilder::ellipsoid` of the engine: 38 copies, 18,656 lines (0.6 %), which only run while loading.

To repeat it (the profile strips the symbols, so they are asked for by environment):

```sh
CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_RELEASE_DEBUG=1 cargo bloat --release --crates
CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_RELEASE_DEBUG=1 cargo llvm-lines --release
```

---

## 3. Explicit Non-Goals (What Does *Not* Pay Off Here)

| Idea | Why We Skip It |
|---|---|
| **Switching languages or adopting generational references** | Rust's borrow checker already gives zero-runtime-overhead CPU safety; generational references add CPU metadata overhead and save **0% VRAM**. |
| **Forcing tiny RAM caps on 16–32 GB PCs** | Unused RAM does not improve FPS; evicting warm caches causes unnecessary streaming stutters. `MemoryBudget` should stay adaptive. |
| **Hardware Mesh Shaders** | Unsupported on Intel UHD 620 (Gen9.5) and non-core in `wgpu`; `20 B` vertices + `u16` indices + LODs are already near-optimal for our target hardware. |
| **Hardware Sparse / Software Virtual Texturing** | Hardware sparse textures are unsupported in `wgpu`, and software VT adds shader indirection complexity that is unjustified for Wiel RTS's procedural + 9 MB texture footprint once `BC7`/`BC5` lands. |

---

## 4. Verification & Benchmarking Protocol

Every phase must be validated in `--release` (not `--profile iter`) on an idle machine:
1. **GPU & VRAM impact**: `sandbox/bench_graphics.txt` (`--gpu-timing`) and `sandbox/bench_bigcity.txt` with `stats` logging active texture/RT/geometry byte counts.
2. **CPU allocation & leak check**: headless map-cycling soak + `sandbox/bench_squad.txt`, checking working set / RSS stability and `cpu_update_ms` p50/p99.
3. **Visual parity**: confirm `TOASTER` and `PHOTOREAL (CLASSIC)` remain visually unchanged in headless captures (`sandbox/graphics_shots.py`).
