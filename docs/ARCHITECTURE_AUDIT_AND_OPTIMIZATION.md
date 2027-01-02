# Visual, Performance & C17/SIMD Architecture Audit (2027-01-02)

> **Purpose**: Consolidates findings from the visual quality audit, performance/bandwidth audit, and critical plan review across all six roadmap plans, plus explicit **C17/AVX2 vs. Rust vs. GPU** decisions.

---

## 1. Zero-Cost & Low-Cost Visual Wins (< 1 ms on Intel UHD 620)

Execute these **before** adding heavier shaders — they deliver the highest visual-quality-per-millisecond ROI:

1. **Fix `post.wgsl` Auto-Exposure & Sharpen Order (~0 ms)**:
   - `post.wgsl:778–784` currently reads a **single center texel** (`vec2(0.5, 0.5)`) for auto-exposure, causing exposure pumping. Replace with a 4-tap quadrant / low-mip average.
   - `post.wgsl:751–766` runs CAS `sharpen` **before** bloom and tonemapping in linear HDR (amplifying ringing). Move `sharpen` post-tonemap in perceptual space.
2. **Rebalance Flat Day Ambient & Fix `AgX` Mismatch (0 ms)**:
   - `src/game/lighting.rs` uses high `TOASTER`-era day ambient (`0.62–0.66` on `BigCity`/`Town`/`Normandy`) that washes out `HIGH`/`ULTRA` sun-vs-shadow contrast when SSILVB GI/AO is active. Lower to `0.28–0.40` on `advanced` presets.
   - `quality.rs:385` forces `Tonemap::Aces` across every preset even though `graphics.rs:831` advertises `AgX` on `LOW`+. Wire `AgX` as default for `LOW`+ and add 3-way lift/gamma/gain to `apply_grade`.
3. **4-Tap PCF on `far_shadow_map` + Reuse in `fs_shafts` (~0.15 ms)**:
   - `fs_photoreal.wgsl:98` uses 1-tap hard shadows beyond `42 m`, creating a harsh cliff. Adding 4-tap PCF and sampling `far_shadow_map` in `fs_shafts` (`post.wgsl:352`) fixes both distant shadows and sunbeams up to `130 m`.
4. **Sync Ground Cloud Shadows (`common.wgsl:633`) (~0.05 ms)**:
   - Make `cloud_shade()` sample `cloud_vol_density()` so ground shadows match visible 3D Nubis3 clouds.
5. **Scale POM Steps by Preset & Add 2-Pass À-Trous GI Denoise (~0.25 ms on High/Ultra)**:
   - Scale POM from hardcoded 8 steps (`8` Medium, `12–16` High/Ultra, `24` Overdrive) and upgrade the 3×3 SSILVB blur (`post.wgsl:300`) to a 2-pass separable à-trous filter.

---

## 2. Critical Design Flaws Caught in the Six Plans (and Fixes)

| Plan | Flaw / Risk Caught | Required Fix |
| --- | --- | --- |
| **Indoor Portal Culling** (`ATMOSPHERE_AND_CULLING_PLAN.md`) | `TOWN` walls are **destructible by panel** (`ruins.rs`). A static window/door portal list would falsely cull exterior objects through a blown-up wall! | Track `broken_panels` per room: either emit each breached panel as an open portal, or automatically bypass portal culling for any damaged room. |
| **Volumetric Clouds** (`ATMOSPHERE_AND_CULLING_PLAN.md`) | `sky.wgsl` Nubis3 clouds run 8–14 steps/frame with **no temporal reprojection**, risking UHD 620 stalls when adding `VALLEY_MIST` / `ANVIL`. | Add quarter-res / temporal reprojection buffer for volumetric clouds before expanding cloud types. |
| **Vehicle 2D Drift & Rollover** (`VEHICLE_PHYSICS_PLAN.md`) | `vehicles/rollover.rs` triggers rollovers from steering + speed alone (`TURN_STRAIN`). Adding ice/mud sliding without coupling `rollover.rs` to tire grip would make cars flip on ice! | Drive `rollover.rs` lateral G from actual `F_lat * surface_traction` so high-grip asphalt rolls SUVs while low-grip ice/mud produces slides/spinouts. |
| **Universal Swimming Nav** (`SWIMMING_AND_DIVING_PLAN.md`) | Letting `nav.rs` flood all ocean cells on `OPEN SEA` / `BIG CITY` harbor would blow up BFS memory and frame time. | Restrict `nav` swim cells to coastal/shallow water (`depth < 12 m` or `< 40 m` from shore); use direct 3D steering (no grid flood) for open-ocean squad swimming. |
| **PBR Terrains & Footprints** (`TEXTURES_FOOTPRINTS_AND_VFX_PLAN.md`) | (1) Expanding `MAT_*` breaks `textures.rs` 18-layer `hd_pack.wtx` test. (2) Raising `MAX_DECALS` to 1024 doubles screen-space decal overdraw on UHD 620. (3) `engine-test/src/textures.rs` decodes BC5 normals on CPU and re-encodes to BC7. | (1) Allow `hd_pack` to override a subset of `MAT_*` slots while procedural fills new layers. (2) Distance-cull (`< 35 m`) and fade footprint decals. (3) Upload native `Bc5RgUnorm` directly without CPU decode/re-encode. |
| **Underwater Particles / Marine Snow** (`DEEP_SEA_AND_SUBMARINE_PLAN.md`) | Reusing `WeatherShow`'s CPU instance submission loop (`900` drops + `220` billboards) wastes shared-memory upload bandwidth on UHD 620. | Move rain, snow, and underwater marine snow / plankton to a **stateless GPU vertex shader / `GpuParticles` compute pass** (zero CPU per-particle uploads). |

---

## 3. C17 / AVX2 (`wiel_physics`) vs. Rust vs. GPU Matrix

### Move to C17 / AVX2 / C++ ISPC (High Verified ROI)
1. **Batched LOS & Ballistics (`senses.rs`, `cover.rs`, `ballistics.rs`)** — Already built in `wiel_physics::bvh::Bvh4` (**72.8× / 128.9×** faster at 10k rays); wire callers to submit flat per-frame ray batches instead of single `World::trace` calls, and fix `World::trace` fallback when hitting lifted props or `overhead` slabs.
2. **Bit-Packed Flow-Field BFS (`nav.rs::flood`)** — Shrinking `blocked` from `1 byte/cell` to `1 bit/cell` fits a `288×288` `BIG CITY` window in **10.4 KiB** (L1-resident). A/B benchmark against the packed Rust queue on an idle PC.
3. **Engine Masked Software Occlusion (`engine-test/src/occlusion.rs`)** — Replace scalar 192×108 rasterizer with AVX2 `MaskedOcclusionCulling` / ISPC 8×4 tile rasterizer for iGPUs.
4. **Engine BC7/BC5 Encoding (`engine-test/src/textures.rs`)** — `ispc_texcomp` / `bc7enc_rdo` + native `Bc5RgUnorm` upload.
5. **Large 3D Fish Schools (Conditional)** — **Only** if `ABYSSAL TRENCH` exceeds **500–2,000+ simultaneous boids** (flat SoA + 3D CSR grid mirroring `crowd_sep`). Below ~256 fish, keep in Rust.

### Keep in Rust or GPU (Do NOT Port to C17)
- **Ambient Wildlife (`WILDLIFE_AND_SEARCH_PLAN.md`)**: `≤256` total entities split across branch-heavy perch/flee state machines → **Rust**.
- **2D Vehicle Physics, Motocross & Jet Ski (`VEHICLE_PHYSICS_PLAN.md`)**: `1–16` active vehicles (`0.06–0.09 ms` in Rust) → **Rust**.
- **Indoor Window Portal Culling**: `1–12` portals per room (`<0.05 ms`) → **Rust**.
- **Rain, Snow, Mist & Underwater Marine Snow**: Stateless camera-relative volumes → **GPU shader / `GpuParticles`** (never CPU C17).
- **Footprints & Tire Tracks**: Sparse event-driven emission → **Rust trigger + GPU `DecalRenderer`**.
- **Traffic (`96`), Pedestrians (`72`), Tactical AI (`squad.rs`, `wits.rs`)**: Too small / branch-heavy → **Rust** (add **AI LOD > 45 m** and `FrameScratch` arena to eliminate `Earth Classic`'s 223-alloc spike).
