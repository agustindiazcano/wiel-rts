# PHYSICS.md — Wiel RTS & `wiel_physics` Physics Reference, Formulas & Benchmarks

> **Scope**: Authoritative physics specification for **Wiel RTS** (`wiel-rts`) and the standalone **`wiel_physics`** crate (`wiel-engine/crates/wiel_physics`). Preserves every formula from the author's original register (Agustín Díaz-Cano), documents how each subsystem works today, compares **TypeScript (`world.ts`) vs. Rapier3D vs. Rust vs. C17 AVX2** across all benchmarks, and tracks what remains.

---

## 1. Register of the Author's Formulas (Díaz-Cano Physics)

Rule: original techniques invented by the author (**Díaz-Cano**) carry his name and technique number on their own; standard literature names are used **only** for pre-existing methods (`JONSWAP`, `TGS Soft`, `Coulomb`, `Archimedes`).
Symbols: $h$ sub-step, $w = 1/m$, $\hat{n}$ unit normal, $\varphi = 1.618034$, $R$ radius, $d$ distance.

| # | Technique | Formula | Status & Location |
|---|---|---|---|
| **1** | **Díaz-Cano Tech. 7 — Hooke contact (position)** | $\text{push} = \frac{\text{overlap}}{w_a + w_b + 1/(k h^2)},\; \vec{x}_a \mathrel{-}= w_a\,\text{push}\,\hat{n},\; \vec{x}_b \mathrel{+}= w_b\,\text{push}\,\hat{n},\; k = 100\,000$ | Implemented in Rust (`src/game/lab/solver.rs`); C17 AVX2 also offers TGS Soft (`phys_solve.h`) |
| **2** | **Díaz-Cano Tech. 7 — Semi-implicit prediction** | $v_y \mathrel{-}= g h;\; \vec{v} \mathrel{*}= \max(0, 1 - \text{airDrag}\cdot h);\; \vec{x} \mathrel{+}= \vec{v} h$ | Implemented in Rust & C17 (`solver.rs`, `phys_solve.h`) |
| **3** | **Díaz-Cano Tech. 7 — Velocity from position** | $\vec{v} = (\vec{x} - \vec{x}_{\text{old}}) / h$ | Implemented in Rust (`solver.rs`) and C17 ragdolls (`phys_ragdoll.h`) |
| **4** | **Díaz-Cano Tech. 7 — Displacement friction** *(Coulomb)* | Cancel tangential slip $\Delta x_t$ up to $\mu \cdot \text{push}$ (accumulated `Grip` across passes) | Implemented in Rust (`solver.rs`) & C17 (`phys_solve.h`) |
| **5** | **Díaz-Cano Tech. 7 — Silk viscosity** | $e = 1 - 0.273 = 0.727$; if $v_{\text{close}} > 1.5\text{ m/s}$, $\text{owed} = e\,v_{\text{close}}$ | Implemented in Rust (`solver.rs`) & C17 (`phys_solve.h`) |
| **6** | **Díaz-Cano Tech. 7 — Ground contact** | $\text{push} = \frac{\text{overlap}}{w + 1/(k h^2)}$, slip cancelled up to $\mu\,\text{push}\,w$, bounce if $v_y < -1.5$ | Implemented with bilinear heightfield normal in Rust & C17 (`phys_static.h`) |
| **7** | **Díaz-Cano Tech. 7 — Sleep & wake** | Touching & $\|\vec{v}\| < 0.3\text{ m/s}$ for `0.25 s` sleeps; wakes on overlap $> 0.008\text{ m}$, impact, blast, wave, or support loss | Implemented in Rust & C17 (`phys_broadphase.h`, `phys_solve.h`) |
| **8** | **Díaz-Cano Tech. 7 — Spatial hash / CSR grid** | 3D hash `(ix*73856093 ^ iy*19349663 ^ iz*83492791)` with dirty-bucket clearing (Rust); 64×64 CSR counting-sort + 8-wide SIMD (C17) | Implemented in Rust (`solver.rs`) & C17 (`phys_broadphase.h`) |
| **9** | **Díaz-Cano Tech. 8 — Blast with saturation `0.25`** | $I = \frac{\text{blastPower}\,(1 - d/R)}{d + 0.25},\; \Delta \vec{v} = \frac{I}{m}\hat{d} + 18(1 - d/R)\hat{y}$ (capped at `60 m/s`) | Implemented in Rust & C17 (`wk_blast` in `wiel_kernels.c`) |
| **10–11** | **Díaz-Cano Tech. 8 — Gravity by push (flat)** | $a_y = -g$ in step 1 (`20 m/s²` game, `9.81 m/s²` ocean, `0` zero-G); support comes from Hooke contact | Implemented in Rust & C17 (`solver.rs`, `phys_solve.h`) |
| **12** | **Díaz-Cano Tech. 8 — Gravity wells & point attractors** | $\vec{a}(\vec{x}) = \sum_s \hat{d}_s \frac{G_{\text{push}} M_s \cdot \text{fade}}{d_s + 0.25}$, $\text{fade} = \max(0, 1 - d_s/R_s)$ (`1` when $R_s \le 0$); $G_{\text{push}} M_s < 0$ acts as antigravity repulsor | Implemented in Rust & C17 (`phys_solve.h`, `phys_zero_g.h`) |
| **13** | **Díaz-Cano Tech. 4 — Hooke wave crest** | $w = (1 - \text{hooke})(s + 0.8\,\text{silk}\cos 2p) + \text{hooke}((1 - |s|)^{\text{pressure}} - 0.45)\cdot 2.15$ | Implemented in Rust (`water.rs`) & C17 AVX2 (`phys_water.h`) |
| **14** | **Díaz-Cano Tech. 6 — Archimedes + volumetric buoyancy** | Spherical-cap submerged fraction $\frac{d^2(3r - d)}{4r^3}$, effective mass $m + 0.5\rho V s_{\text{whole}}$, quadratic drag + calming; extended to **Díaz-Cano Inverse-Archimedes 3D overlap pressure** in `phys_crowd.h` & `phys_zero_g.h` | Implemented in Rust (`solver.rs`) & C17 AVX2 (`phys_water.h`, `phys_crowd.h`, `phys_zero_g.h`) |
| **15** | **Díaz-Cano Tech. 9 — Whirlpool funnel** | $y_{\text{funnel}} = \frac{-20 s}{1 + (r/R)^{1.65} + 0.25}$ | Implemented in Rust & C17 AVX2 (`phys_water.h`) |
| **16** | **Díaz-Cano Tech. 9 — Whirlpool flow ("Law 3")** | $r_n = 14.5 r/R$; $v_{\text{tan}} = \frac{28 s}{(r_n^2 + 32)^{1/4}}$; $v_{\text{in}} = 1.35 K_{\text{spiral}} v_{\text{tan}}$, $K_{\text{spiral}} = \frac{2\ln\varphi}{\pi}$ | Implemented in Rust & C17 AVX2 (`phys_water.h`) |
| **17** | **Díaz-Cano Tech. 9 — Whirlpool 3-arm spiral wave** | $\sin(3\theta + 0.85 K_{\text{spiral}} r_n - 3.4 t)\cdot 1.2 s\, e^{-0.025 r_n}\,\text{smoothstep}(2, 14, r_n)$ | Implemented in Rust & C17 AVX2 (`phys_water.h`) |
| **18** | **Díaz-Cano Tech. 9 — Whirlpool geyser** | Below `-5 m` and $r_n < 6$: $v_y = (14 + 8s)\,\text{geyser}$, outward $4\,\text{geyser}$ | Implemented in Rust (`water.rs`) & C17 (`solver.rs`) |
| **19** | **Tech. 11 — Vogel spiral spawn** | $\theta = n \cdot 2.3999632$, $r \propto \sqrt{n}$ | Used across labs & benchmarks (`solver.rs`, `crowd.rs`, `space.rs`) |
| **20** | **Díaz-Cano Tech. 5 — Golden-ratio wave spectrum** | 8 waves at golden angle pulled `+0.38` toward `+Z`, scaling amp $\times 0.73$, freq $\times 1.42$, speed $\times 1.12$, pressure $\times 1.08$ (alongside standard `JONSWAP`) | Implemented in Rust (`water.rs`) & C17 AVX2 (`phys_water.h`) |

---

## 2. Physics Subsystems & What Each One Does

| Subsystem | Location | Role & Algorithms |
|---|---|---|
| **Rigid Bodies & Buoyancy** | `wiel_physics`: `csrc/phys/phys_{broadphase,static,solve,water}.h` + `wiel-rts/src/game/lab/{solver,water}.rs` | Balls, 8-sphere crates, terrain heightfield, BVH4 static boxes, blasts, Technique 8 gravity wells (`reach <= 0` infinite, `strength < 0` repulsor), JONSWAP / Golden / Sapito waves, wind (`1 + 0.9w` height, `1 + 0.35w` speed, `+3w` current) & frozen (`1 - frozen`) coupling. |
| **13-Point Ragdolls** | `wiel_physics`: `csrc/phys/phys_ragdoll.h`, `src/ragdoll.rs` + `wiel-rts/src/game/{ragdoll,limp,tumble}.rs` | 8-wide SIMD XPBD ragdolls (13 limbs, 34 distance/min-distance links, knee/head angular limits) with per-body ground patches & local boxes; used for corpses and living blast-thrown units. |
| **Structural Collapse Graph** | `wiel_physics`: `csrc/phys/struct_graph.h`, `src/struts.rs` + `wiel-rts/src/game/{ruins,debris}.rs` | BFS support graph in C17 determining which building panels remain supported when walls are destroyed. |
| **Living Crowd Separation (100–10,000+ units)** | `wiel_physics`: `csrc/phys/phys_crowd.h`, `src/crowd.rs` | Fused 64×64 CSR 2D AVX2 pass computing hard separation (`Linear` or **Inverse-Archimedes spherical-cap volumetric overlap pressure** $V_{\text{cap}} = \frac{h^2(3r - h)}{4r^3}$), soft crowd dispersion, and pack neighbor counts in 1 zero-alloc call. |
| **Zero-G & Tunable-Gravity 6-DoF Spacecraft** | `wiel_physics`: `csrc/phys/phys_zero_g.h`, `src/space.rs` | 8-wide SIMD 6-DoF quaternion dynamics (zero gimbal lock), true 3-axis local inertia + Euler gyroscopic term, continuous 3D gravity vector (`0` = 0-G, Moon, Mars, Earth, antigravity), Technique 8 wells, physically-clamped **Flight Assist / RCS (`assist ∈ [0, 1]`)**, off-center ballistic recoil (`apply_impulse`), and 3D CSR collisions (`Linear3D` or `InverseArchimedes3D`). |
| **Swimming, Diving, Slopes & Surface Traction** | `wiel-rts/src/game/harm.rs` | `Status::submerge(dt, depth)` (`SWIM_DEPTH = 0.9 m`, `MAX_DIVE_DEPTH = 8.0 m`, `DIVE_SPEED = 2.4 m/s`, breath drain & drowning damage at 0), `slope_speed_mult(slope)`, and `GroundSurface::{Dry, Snow, Mud, Sand, Ice}` traction multipliers. |
| **5-Point Boat Wave Riding (`rideWaves`)** | `wiel-rts/src/game/lab/water.rs` + `src/game/vehicles.rs` | Samples center, bow, stern, port, and starboard wave heights to compute mean hull lift, bow-to-stern pitch, and port-to-starboard roll. |
| **Ballistics & Hit Zones** | `wiel-rts/src/game/ballistics.rs`, `world.rs`, `munitions.rs`, `ordnance.rs` | 3-capsule posed hitboxes (`Head` ×2.5, `Torso` ×1.0, `Legs` ×0.55), 3D slab `Aabb::enter_ray`, bouncing grenades, 40 mm launchers, guided missiles, and 3-tier blast shock (`shock.rs`). |

---

## 3. Benchmark History & Live Comparison (TS vs. Rapier3D vs. Rust vs. C17 AVX2)

### 3.1 Historical TypeScript (`world.ts`, Node 24) vs. Rapier3D vs. `wiel_physics` C17 AVX2

| Scene (1/60 s step) | TS `world.ts` (before) | TS `world.ts` (after dirty+sleep) | Rapier3D (Node 24) | Rust `wiel-rts` (`release`) | C17 AVX2 (`release`) | C17 AVX2 (`iter`, 2026-12-30) |
|---|---:|---:|---:|---:|---:|---:|
| 100 balls falling | 1.00 ms | 0.60 ms | 3.04 ms | — | — | — |
| 300 balls falling | 3.40 ms | 2.13 ms | 3.75 ms | — | — | — |
| 600 balls falling | 8.35 ms | 4.51 ms | 11.08 ms | — | — | — |
| **1,000 balls falling** | 9.90 ms | 8.40 ms | 12.53 ms | 1.411 ms | **0.364 ms** | **0.870 ms** |
| **91-ball pyramid (10 s sag)** | 2.6 cm | 0.5 cm | 2.9 cm (boxes) | 1.82 cm (sleep on) | **0.16 cm** (even sleep off) | **0.16 cm** |
| **55-crate pyramid (awake)** | — | ~3.2 ms (`0.48 cm`) | 0.6 ms (`0.1 cm`) | 1.386 ms | **0.347 ms** (`0.11 cm`) | **0.969 ms** |

### 3.2 Rigid Bodies, Water & Ragdolls (`side_by_side`, `stress_side_by_side`, `ragdolls_side_by_side` — measured 2026-12-30, `--profile iter`, AVX2)

| Scene | Rust (median / p99) | C17 AVX2 (median / p99) | Speedup |
|---|---:|---:|---:|
| 1,000 balls falling | 2.943 / 5.149 ms | **0.870** / 2.083 ms | **3.38×** |
| 1,000 balls in a heap (awake) | 12.072 / 63.353 ms | **4.164** / 46.514 ms | **2.90×** |
| 2,400 balls in a heap (awake) | 42.083 / 76.874 ms | **13.415** / 42.782 ms *(4.35 ms in `--release`)* | **3.14×** |
| 5,000 balls in a heap (awake) | 124.04 / 185.21 ms | **46.94** / 77.65 ms *(13.29 ms in `--release`)* | **2.64×** |
| 10,000 balls in a heap (awake) | 245.50 / 396.52 ms | **95.07** / 176.40 ms *(30.87 ms in `--release`)* | **2.58×** |
| 4,000 balls, 2 clouds colliding at 15 m/s | 38.38 / 86.75 ms | **9.61** / 25.90 ms *(3.97 ms in `--release`)* | **3.99×** |
| 55 crates awake | 3.831 / 19.371 ms | **0.969** / 1.772 ms | **3.95×** |
| 300 crates awake (2,400 spheres) | 21.896 / 78.975 ms | **3.441** / 40.692 ms *(1.12 ms in `--release`)* | **6.36×** |
| 1,000 crates stacked (8,000 spheres) | 68.08 / 122.96 ms | **9.58** / 28.29 ms *(4.84 ms in `--release`)* | **7.11×** |
| 2,000 balls + blasts every 0.5 s | 17.73 / 55.18 ms | **5.90** / 34.43 ms | **3.00×** |
| 300 crates + blasts every 0.5 s | 21.98 / 65.26 ms | **3.88** / 39.36 ms | **5.67×** |
| Water `Standard` (500 floating bodies) | 8.355 / 55.592 ms | **1.645** / 27.952 ms *(0.58 ms in `--release`)* | **5.08×** |
| Water `Golden` (500 floating bodies) | 9.074 / 43.097 ms | **1.713** / 29.091 ms *(0.56 ms in `--release`)* | **5.30×** |
| Water `Sapito` (500 floating bodies) | 8.742 / 42.882 ms | **1.659** / 19.743 ms *(0.54 ms in `--release`)* | **5.27×** |
| 24 ragdolls + blasts | 0.761 / 8.647 ms | **0.227** / 9.063 ms | **3.36×** |
| 96 ragdolls + blasts | 3.327 / 35.913 ms | **0.850** / 18.733 ms | **3.91×** |
| 200 ragdolls + blasts | 6.627 / 17.136 ms | **1.646** / 14.261 ms | **4.03×** |
| 1,000 ragdolls + blasts | 26.473 / 47.720 ms | **6.582** / 13.023 ms | **4.02×** |

### 3.3 Living Units Colliding (`crowd_sep_bench` in `wiel_physics` `--release` + `ZombieManager::crowd_cost` in `wiel-rts` `--profile iter`)

**New C17 AVX2 `phys_crowd.h` (`wiel_physics`, `--release`, 100 to 10,000 living units):**

| Units | Law | Rust (median / p99) | C17 AVX2 (median / p99) | Speedup |
|---:|---|---:|---:|---:|
| 100 | Linear | 0.277 / 0.514 ms | **0.107** / 0.181 ms | **2.58×** |
| 500 | Linear | 2.275 / 40.761 ms | **0.575** / 25.216 ms | **3.95×** |
| 1,000 | Linear | 5.719 / 57.177 ms | **1.243** / 36.741 ms | **4.60×** |
| 5,000 | Linear | 50.097 / 76.743 ms | **5.933** / 40.919 ms | **8.44×** |
| 10,000 | Linear | 89.667 / 137.471 ms | **14.127** / 47.851 ms | **6.35×** |
| 100 | Inverse-Archimedes | 0.291 / 0.541 ms | **0.115** / 0.136 ms | **2.53×** |
| 500 | Inverse-Archimedes | 2.365 / 22.127 ms | **0.581** / 0.783 ms | **4.07×** |
| 1,000 | Inverse-Archimedes | 5.035 / 33.537 ms | **1.133** / 8.336 ms | **4.44×** |
| 5,000 | Inverse-Archimedes | 36.880 / 71.718 ms | **6.072** / 35.838 ms | **6.07×** |
| 10,000 | Inverse-Archimedes | 63.907 / 113.502 ms | **14.192** / 35.776 ms | **4.50×** |

**Current full `ZombieManager::update` (Rust, before wiring `phys_crowd.h`, `--profile iter`):**
- 500 hostiles: `4.331 ms` mean (`p99 16.515 ms`, grid rebuild `0.0846 ms`)
- 2,000 hostiles: `15.234 ms` mean (`p99 33.320 ms`, grid rebuild `0.1579 ms`)
- 5,000 hostiles: `38.817 ms` mean (`p99 65.166 ms`, grid rebuild `0.3239 ms`)
- Flow field `288 × 288` (`BIG CITY`, `Nav::flood`): `4.599 ms` (`76,896` cells reached)

### 3.4 Zero-G 6-DoF Spacecraft & Flying Units (`zero_g_bench` in `wiel_physics` `--release`, with RCS + Technique 8 Well + 3D CSR Collisions)

| Ships / 6-DoF Units | 3D Collision Law | Rust (median / p99) | C17 AVX2 (median / p99) | Speedup |
|---:|---|---:|---:|---:|
| 100 | Linear3D | 0.172 / 31.505 ms | **0.137** / 0.840 ms | **1.26×** |
| 500 | Linear3D | 1.086 / 34.414 ms | **0.629** / 19.185 ms | **1.73×** |
| 1,000 | Linear3D | 2.498 / 8.950 ms | **1.274** / 2.928 ms | **1.96×** |
| 5,000 | Linear3D | 13.859 / 24.721 ms | **6.608** / 12.470 ms | **2.10×** |
| 10,000 | Linear3D | 38.831 / 44.014 ms | **15.688** / 26.511 ms | **2.48×** |
| 100 | **Inverse-Archimedes 3D** | 0.143 / 0.416 ms | **0.112** / 0.213 ms | **1.27×** |
| 500 | **Inverse-Archimedes 3D** | 0.824 / 1.831 ms | **0.468** / 0.833 ms | **1.76×** |
| 1,000 | **Inverse-Archimedes 3D** | 1.972 / 2.681 ms | **1.055** / 1.422 ms | **1.87×** |
| 5,000 | **Inverse-Archimedes 3D** | 9.571 / 13.954 ms | **4.634** / 6.789 ms | **2.07×** |
| 10,000 | **Inverse-Archimedes 3D** | 25.828 / 35.216 ms | **11.054** / 15.254 ms | **2.34×** |

> **Key takeaway**: In 3D zero-G collisions, **Díaz-Cano Inverse-Archimedes volumetric overlap pressure ($V_{\text{cap}}$)** is **25–30% faster** than linear repulsion in single-threaded runs (`4.63 ms` vs `6.61 ms` at 5,000 ships; `11.05 ms` vs `15.69 ms` at 10,000 ships) because its $C^1$-smooth cubic-hardening curve avoids stiff rebound oscillations and keeps 3D cell density lower.

### 3.5 Multithreaded Persistent Pool + Fine `128×128` Grid (`wiel_physics` `WK_ABI = 6`, `--release`, 4 threads on i5-8365U 15 W)

Zero-alloc persistent worker pool (`src/pool.rs`, bit-for-bit identical to 1 thread) + lock-free C17 AVX2 range kernels (`wk_crowd_sep_range`, `wk_space_integrate_range`, `wk_space_collide_range`, `ragdolls_parallel`):

| Workload | 500 | 1,000 | 5,000 | 10,000 | Speedup vs Rust 1T (at 10k) |
|---|---:|---:|---:|---:|---:|
| **Crowd Pure Collision (`128×128` fine-grid, Linear, 4T)** | **0.482 ms** | **0.569 ms** | **1.662 ms** | **3.391 ms** | **3.36×** *(26× vs original 5m Rust)* |
| **Crowd Pure Collision (`128×128` fine-grid, Díaz-Cano Inverse-Archimedes, 4T)** | **0.420 ms** | **0.548 ms** | **1.814 ms** | **3.466 ms** | **3.67×** *(18× vs original 5m Rust)* |
| **Crowd Full Tactical (`5 m` pack + `2.6 m` crowd, Inverse-Archimedes, 4T)** | **0.682 ms** | **1.039 ms** | **3.557 ms** | **8.494 ms** | **11.47×** |
| **Zero-G 6-DoF Fleet (`Linear3D`, RCS + Tech. 8 well, 4T)** | **0.820 ms** | **0.944 ms** | **4.286 ms** | **9.404 ms** | **7.04×** |
| **Zero-G 6-DoF Fleet (`InverseArchimedes3D`, RCS + Tech. 8 well, 4T)** | **0.745 ms** | **1.210 ms** | **5.680 ms** | **12.369 ms** | **7.06×** |

---

## 4. Live physics

Grounded movement samples the grade one meter ahead. Sand, snow, ice and loose crater soil change acceleration and speed. Raised floors use normal traction. The player, squad and hostiles share the same surface rules.

The exposure update measures water depth at the feet. Broken lake ice in SNOW TOWN, wet custom maps, sea maps and the BIG CITY shoreline use their respective water levels. At 0.9 m or deeper the oxygen display counts down over 18 seconds. Humans and land beasts take damage at zero oxygen. Shallower water or dry ground restores a full supply in four seconds. This is automatic exposure, with no separate dive control.

In PHYSICS LAB, use `lab station zerog go` and then `lab station zerog start 1` (drift) or `lab station zerog start 2` (assist). The 24 m cube uses local coordinates and no gravity wells. The arena and the legacy `lab zerog N` chamber experiment share a fleet. Switching experiments replaces it. In HIVE WORLD, `voyage 6dof on` enables manual dropship controls in open space. See [controls](../CONTROLS.md) and [the sandbox tour](../sandbox/live_physics.txt).

## 5. Remaining work

- Live crowd A/B toggle and AI LOD beyond 45 m.
- Free diving and EVA controls.
- Static **BVH4** batched LOS/ballistics (`world_bvh4.c`) + bit-packed `Nav::flood` (`crowd_nav.c`).
- True 3×3 world inertia tensor + native OBB Box-Box SAT in `phys_solve.h`, 3D CSR broadphase for tall rigid heaps, ragdoll buoyancy & ragdoll-ragdoll collisions.
