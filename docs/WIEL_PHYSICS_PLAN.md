# `wiel_physics` Extraction Plan (Workspace Crate in `wiel-engine`)

> **Status**: Completed (`wiel-engine` `v0.1.29` tagged & pinned in `wiel-rts/Cargo.toml`).
> **Repository boundary**: The new `wiel_physics` crate lives inside the **`wiel-engine`** repository as a Cargo workspace member (`crates/wiel_physics/`). `wiel_engine` optionally re-exports it behind a Cargo feature flag (`physics`). **`wiel-rts`** consumes it via `wiel_engine` (or directly from the same git tag) and keeps only game-specific wiring (soldier/creature forms, rendering, lab stations, combat rules).
> **Constraints**: Zero per-frame heap allocations (`game_p50 == 0` under `--features alloc-meter`), deterministic cross-ISA results (`Scalar` / `SSE2` / `AVX2` parity), pure-Rust fallback when `c-kernels` is disabled or on `wasm32`, and zero dependency from `wiel_physics` on `wiel_engine` (`wgpu`/`winit`).

---

## 1. Target Architecture

`wiel-engine` is already a Cargo workspace (`members = ["web"]`, root package `wiel_engine`). Adding `crates/wiel_physics` as a workspace member keeps **one repository and one release tag** while cleanly separating physics from GPU rendering:

```text
wiel-engine/                         # Single repo, single git tag (e.g. v0.1.29)
├── Cargo.toml                       # [workspace] members = ["web", "crates/wiel_physics"]
├── src/                             # wiel_engine (renderer, audio, input, sea, ...)
│   └── lib.rs                       # #[cfg(feature = "physics")] pub use wiel_physics as physics;
├── web/                             # wasm32 demo (compiles without C compiler)
└── crates/
    └── wiel_physics/                # Standalone physics crate (no wgpu / winit)
        ├── Cargo.toml               # features: default = ["c-kernels"], c-kernels = ["dep:cc"]
        ├── build.rs                 # Builds csrc/ (Scalar, SSE2, AVX2) when c-kernels & !wasm32
        ├── csrc/                    # Moved from wiel-rts/csrc/
        │   ├── simd.h
        │   ├── wiel_kernels.h
        │   ├── wiel_kernels.c
        │   └── phys/
        │       ├── phys_kernel.c
        │       ├── phys_broadphase.h
        │       ├── phys_ragdoll.h
        │       ├── phys_solve.h
        │       ├── phys_state.h
        │       ├── phys_static.h
        │       ├── phys_water.h
        │       └── struct_graph.h
        └── src/
            ├── lib.rs               # Public API: Isa, best_isa, rigid, ragdoll, struts, water, blast
            ├── ffi.rs               # Safe FFI door (moved from wiel-rts/src/game/kernels.rs)
            ├── rigid.rs             # Rigid-body/sphere solver + buoyancy (Rust fallback + C17 dispatch)
            ├── ragdoll.rs           # 13-point ragdoll core, Land trait, 8-wide SoA Batch & Motion
            ├── struts.rs            # Structural support graph (Struts::hold, Rust + C17)
            ├── water.rs             # Wave/whirlpool surface, normal & flow sampling (Rust + C17)
            └── blast.rs             # Radial impulse/blast kernel (Rust + C17)
```

### Dependency & Feature Matrix

| Consumer | Cargo dependency | What gets compiled |
|---|---|---|
| **Standard game (like `wiel-rts`)** | `wiel_engine = { git = "...", tag = "v0.1.xx", features = ["physics"] }` | Renderer + `wiel_physics` (with C17 AVX2/SSE2/Scalar kernels) |
| **Game without physics (or custom physics like Rapier/Jolt)** | `wiel_engine = { git = "...", tag = "v0.1.xx" }` (or `default-features = false`) | Renderer only — no `cc`, no C compiler, no `csrc/` |
| **Headless server / simulation / tool / unit tests** | `wiel_physics = { git = "...", tag = "v0.1.xx" }` | Physics only — no `wgpu`, no `winit`, fast build |
| **Browser (`wasm32`) or pure-Rust build** | `wiel_physics = { ..., default-features = false }` | Pure-Rust fallback automatically (zero C toolchain required) |

> **Default feature policy in `wiel_engine`**: Expose `physics = ["dep:wiel_physics"]` and `physics-c-kernels = ["physics", "wiel_physics/c-kernels"]`. Recommend keeping `physics` **opt-in** on `wiel_engine` (or enabled in `default` on native targets and disabled on `wasm32`) so `wiel_engine`'s `web/` crate and lightweight tools never require a C compiler by accident.

---

## 2. What Moves vs. What Stays in `wiel-rts`

### Moves to `wiel-engine/crates/wiel_physics`
1. **All C17 kernels & build script**:
   - `csrc/**` (all 11 files: `simd.h`, `wiel_kernels.{h,c}`, `csrc/phys/*.{c,h}`).
   - `build.rs` multi-ISA compilation (`wiel_kernels`, `wiel_phys_scalar`, `wiel_phys_sse2`, `wiel_phys_avx2`), guarded by `#[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]`.
2. **Safe FFI layer (`src/game/kernels.rs` -> `wiel_physics::ffi`)**:
   - `Isa`, `best_isa()`, `Box3`, `Whirl`, `WaterShape`, `WellAt`, `Step`, `Bodies`, `Phys`, `Blast`, `blast()`, `ragdolls()`, `hold()`, `sample_water()`.
   - Constants `MAX_WAVES = 8` and `MAX_WHIRLPOOLS = 2` defined in `wiel_physics` (with a compile-time `const_assert` in `wiel_engine::sea` guaranteeing parity, so `wiel_physics` never depends on `wiel_engine`).
3. **Game-agnostic Rust physics core + pure-Rust fallbacks**:
   - `src/game/struts.rs` -> `wiel_physics::struts` (`Struts`, `GONE`, `THERE`, `ROOTED`, `NEVER`, `hold`, `hold_rust`).
   - Core ragdoll simulation from `src/game/ragdoll.rs` -> `wiel_physics::ragdoll` (`LIMBS`, `LINKS`, `Land`, `Batch`, `Motion`, `Backend`, stepping & settling logic, without `Renderer` or `Form`).
   - Core rigid-body/buoyancy solver and wave/whirlpool sampler from `src/game/lab/solver.rs` and `src/game/lab/water.rs` -> `wiel_physics::rigid` and `wiel_physics::water`.

### Stays in `wiel-rts`
- `src/game/ragdoll/form.rs` and mesh/bone drawing (`Renderer`, `PIECES`, soldier/zombie/xeno visual proportions).
- `src/game/limp.rs`, `src/game/tumble.rs`, `src/game/shock.rs`, `src/game/thrown.rs`, `src/game/wounded.rs`, `src/game/ruins.rs`, `src/game/debris.rs` (gameplay rules wired on top of `wiel_engine::physics`).
- `src/game/lab.rs`, `src/game/lab/stations.rs`, `src/game/models/lab.rs`, `src/game/models/water_lab.rs` (the interactive labs and HUD).
- `src/game/console.rs` commands (wired to `wiel_engine::physics::best_isa()` / backend selection).

---

## 3. Phased Execution Plan

### Phase 1 — Scaffold `crates/wiel_physics` in `wiel-engine`
- Add `"crates/wiel_physics"` to `[workspace] members` in `wiel-engine/Cargo.toml`.
- Create `crates/wiel_physics/Cargo.toml` with minimal dependencies:
  - `glam = "0.29"`
  - `[build-dependencies] cc = { version = "1", optional = true }`
  - `[features] default = ["c-kernels"]; c-kernels = ["dep:cc"]`
- Copy `csrc/` and the `build.rs` multi-ISA C17 build logic into `crates/wiel_physics/`, adding `CARGO_CFG_TARGET_ARCH != "wasm32"` guard so browser builds never invoke `cc`.
- Port `src/game/kernels.rs` into `crates/wiel_physics/src/ffi.rs` with zero references to game types.

### Phase 2 — Extract Pure-Rust Physics Modules & Parity Tests
- Move `Struts` (`struts.rs`), ragdoll core (`Land`, `Batch`, `Motion`, `LIMBS`, `LINKS`, scalar/Rust step), `Blast`, and the rigid-body/water solver cores into `crates/wiel_physics/src/`.
- Move all physics parity and determinism unit tests into `crates/wiel_physics` (`Scalar` vs `SSE2` vs `AVX2` vs pure-Rust `hold_rust` / ragdoll / blast / water / rigid solver).
- Verify inside `wiel-engine`:
  - `cargo test -p wiel_physics` (C17 kernels enabled)
  - `cargo test -p wiel_physics --no-default-features` (pure-Rust fallback)
  - `cargo check --manifest-path web/Cargo.toml --target wasm32-unknown-unknown` (no C compiler needed on web)

### Phase 3 — Wire Optional Feature in `wiel_engine`
- In `wiel-engine/Cargo.toml`, add optional path dependency:
  ```toml
  wiel_physics = { path = "crates/wiel_physics", optional = true, default-features = false }
  ```
- Add features:
  ```toml
  [features]
  physics = ["dep:wiel_physics"]
  physics-c-kernels = ["physics", "wiel_physics/c-kernels"]
  ```
- In `wiel-engine/src/lib.rs`, re-export `#[cfg(feature = "physics")] pub use wiel_physics as physics;` and add a compile-time assertion matching `sea::MAX_WAVES` / `sea::MAX_WHIRLPOOLS` with `wiel_physics`.
- Verify `cargo check` (without `physics`), `cargo check --features physics`, and `cargo check --features physics-c-kernels`.

### Phase 4 — Migrate `wiel-rts` to Consume `wiel_engine::physics`
- Test locally first using the Cargo path patch workflow (`AGENTS.md`):
  ```sh
  cargo build --profile iter --config "patch.'https://github.com/agustindiazcano/wiel-engine'.wiel_engine.path='../engine-test'"
  ```
- Update `wiel-rts/Cargo.toml`:
  - Enable `features = ["physics"]` on `wiel_engine` (and map `c-kernels = ["wiel_engine/physics-c-kernels"]`).
  - Remove `[build-dependencies] cc` and delete `wiel-rts/build.rs`, `wiel-rts/csrc/`, and `wiel-rts/src/game/kernels.rs`.
- Replace internal imports in `src/game/ragdoll.rs`, `src/game/struts.rs`, `src/game/debris.rs`, `src/game/lab.rs`, `src/game/lab/solver.rs`, `src/game/lab/water.rs`, `src/game/console.rs`, and `src/game/mod.rs` with `wiel_engine::physics::*`.
- Run full verification in `wiel-rts`:
  - `cargo test --profile iter` (both default `c-kernels` and `--no-default-features --features cpu-assist`)
  - Allocation audit (`--features alloc-meter`): confirm `game_p50 == 0`
  - Headless tours covering ragdolls, destruction (`TOWN`/`SNOW TOWN`), `PHYSICS LAB`, and `WATER LAB`.

### Phase 5 — Tag, Pin & Clean Up
- Merge and tag `wiel-engine` (e.g. `v0.1.29`), updating `wiel-engine/AGENTS.md`, `PENDING.md`, and `LASTCONTEXT.md`.
- Update `tag = "v0.1.29"` in `wiel-rts/Cargo.toml` (clean `Cargo.lock`, no local path patches).
- Update `wiel-rts/AGENTS.md` architecture tree to reflect that physics kernels now live in `wiel-engine/crates/wiel_physics`.

---

## 4. Risks & Mitigations

- **ABI drift between C17 and Rust**: Keep `WK_ABI` assertion inside `wiel_physics` and co-locate `csrc/wiel_kernels.h` with `ffi.rs` in the same crate so both are always edited and tested together.
- **Ragdoll `Form` / rendering coupling**: Keep `ragdoll::Form`, `PIECES`, and `Renderer` calls in `wiel-rts`; `wiel_physics::ragdoll` only operates on generic 13-point `Vec3` arrays, `Batch`, `Motion`, and the `Land` trait.
- **WASM / non-x86 builds**: Guard `cc` and x86 SIMD flags in `crates/wiel_physics/build.rs` with `target_arch == "x86_64"` and `target_arch != "wasm32"`, ensuring `wiel-engine/web` and non-x86 targets build cleanly.
- **Zero-alloc guarantee**: Keep `wk_struct_hold` queue buffer reusable (pass `&mut Vec<u16>` scratch buffer in `wiel_physics::struts::hold_into`) to remove even the temporary `vec!` currently in `kernels::hold`.
