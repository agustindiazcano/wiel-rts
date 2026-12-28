# Wiel 3D Studio — Agent-First Headless & Interactive 3D Asset Compiler in Rust

> **Status**: SOTA research & architecture complete (2026-12-27). Ready for Milestone 0 implementation.
> **Scope**: Standalone Rust tool (`crates/wiel_studio/`, zero compile-time coupling to `wiel_rts`, designed from day 1 to extract cleanly into its own repository), launched from `wiel_rts`'s menu (`3D STUDIO`) and live-previewed inside `wiel_rts` via the new `MODEL SHOWCASE` map (`MapId::ModelShowcase`).

---

## 1. System Vision & Design Principles

Replace the manual **Blender + Meshy** workflow with a **self-contained, agent-first Rust 3D & Animation Studio** capable of taking reference photos or videos (or natural-language motion instructions), producing **realistic, game-ready, non-AI-slop 3D assets**, separating functional parts (transparent glass, spinning wheels, rotors, gun slides/cylinders), texturing with editable layered PBR materials, auto-rigging and animating anything naturally, visually self-validating via headless `wgpu` renders, and exporting clean **glTF 2.0 / `.glb`** (and `wiel-engine` `.chr` skeletons).

### Core Architectural Rules
1. **Zero "AI Slop" Policy**: Never ship raw blobby single-mesh AI outputs. Combine commercial-safe neural generation (macro form / silhouette / multi-view) with deterministic Rust geometry processing (`manifold-rust`, `meshopt`, `opensubdiv-rs`), part decomposition, parametric bases for humans/wheels/rotors, and procedural layered PBR materials.
2. **Agent-First Surface**: Strict declarative JSON/TOML Asset IR (`schemars 1.0`), 24–30 atomic CLI / stdio JSON-RPC 2.0 commands, offline searchable CLI docs (`wiel_studio docs ls/find/cat`), `wiel_studio doctor`, optional MCP server, and closed-loop visual + deterministic JSON validation (`validate_and_render`).
3. **Commercial-Safe Default Stack**: Default strictly to **MIT / Apache-2.0 / CC0** models and crates. License-restricted SOTA models (`Hunyuan3D 2.1`, `PartField`, `PartPacker`, `GVHMR`, `HY-Motion 1.0`, `SMPL-X`) are isolated behind opt-in R&D plugins and never required for production builds.
4. **Standalone & Repo-Extractable**: Lives initially as a separate Cargo workspace member (`crates/wiel_studio/`) with **zero** Cargo dependency on `wiel_rts` or `wiel_engine`. Communicates with `wiel_rts` purely through a CLI launch contract (`wiel_studio --export-dir <path>`) and `.glb` files on disk.

---

## 2. Evaluation of Vercel Labs' `vgpu` (`https://vgpu.sh`)

> Full notes in [docs/VGPU.md](VGPU.md) and existing prototype in `tools/vgpu-lab/`.

**Verdict: Do NOT depend on `vgpu` — replace it entirely with our native Rust `wgpu` headless renderer.**

### Evidence from `tools/vgpu-lab/` (`vgpu@0.7.1`)
- `vgpu` is a TypeScript/Node WebGPU wrapper over Dawn for shaders and small scenes. It has **no glTF/GLB importer or exporter**, **no 3D modeling/CSG/retopology**, **no UV unwrapping**, **no PBR baking**, **no rigging/animation**, and **no native Rust integration**.
- Our own `tools/vgpu-lab/view.mjs` and `character.mjs` already had to hand-roll a binary GLB parser, a JS BC1/BC3 texture decoder, orbit camera math, 2×2 CPU supersampling, and WGSL shaders. `vgpu` only provided a thin Node wrapper around WebGPU device setup and PNG readback.
- Building the renderer natively in Rust + `wgpu` gives us **zero Node/npm/Dawn dependency**, **zero disk serialization overhead** (renders directly from live in-memory meshes/rigs/materials), **native GPU BC1/BC3/BC7 textures**, and **100% WGSL parity with `wiel-engine`**.

### What We Borrow from `vgpu`'s Agent-First UX
1. **`wiel_studio doctor`**: Single deterministic JSON check for `wgpu` adapter/backend (DX12/Vulkan), headless offscreen surface creation, and optional Python/CUDA sidecar availability.
2. **Offline Agent-Searchable Docs & MCP**: `wiel_studio docs ls|find|cat` + `--help-json` + optional local MCP server so agents never hallucinate outdated commands or schemas.
3. **First-Class Diagnostic Render Modes**: Turntable contact sheets, side-by-side diff grids, wireframe overlay, world/tangent normal view, UV checker, silhouette mask, clay/AO, and bone/pivot overlays.
4. **`naga`-Powered WGSL Validation**: Static WGSL reflection and shader preview (`anim_*.wgsl`, PBR shaders) directly inside the Rust binary.

---

## 3. Recommended Rust Stack & Architecture Boundaries (Windows MSVC + WSL/Linux)

### 3.1 Crate Selection (Verified 2025–2026)

| Domain | Crate | Version | MSVC Risk | Notes |
| :--- | :--- | :--- | :---: | :--- |
| **glTF Import** | `gltf` | `1.4.1` | Low | Pure Rust; supports `KHR_materials_transmission`, `ior`, `clearcoat`, `volume`, `texture_transform`, skins, morphs, animations. |
| **glTF Export** | `gltf-json` + custom GLB packer | `1.4.1` | Low | Deterministic byte-aligned `.glb` writer (~200 LOC) with full PBR extension & animation channel control. |
| **IR & Schema** | `serde` + `schemars` | `1.0.x` / `1.0.x` | Low | Use `schemars 1.0` (clean JSON Pointer `$ref`, low compile bloat). |
| **CLI & Agent RPC** | `clap` + stdio JSON-RPC 2.0 | `4.6.x` | Low | Line-delimited JSON-RPC over stdin/stdout (zero HTTP/async overhead for CLI agents). |
| **Exact Booleans / CSG** | `manifold-rust` | `0.19.x` | Low | Pure-Rust port of `elalish/manifold` with bit-identical parity & `rayon` — zero CMake/C++ friction. |
| **Decimation / Hard Edges** | `meshopt` | `0.7.x` | Low–Med | C++ `meshoptimizer` via `cc` (MSVC already installed); supports `SimplifyLockBorder` & `vertex_lock` for sharp edges. |
| **Subdivision Surfaces** | `opensubdiv-rs` | Pure Rust | Low | Safe pure-Rust Catmull-Clark/Loop + Pixar Uniform & Chaikin semi-sharp creases (avoids CMake OpenSubdiv friction). |
| **UV Unwrapping** | `xatlas` (thin `cc`-only C shim) | Vendored | Low–Med | Avoid `bindgen`/`libclang` SDK header failures on MSVC by wrapping `xatlas.cpp` in a tiny `extern "C"` shim compiled via `cc` (matching `wiel-rts/csrc/`). |
| **Tangents** | `mikktspace` | `0.3.x` | Low | Canonical MikkTSpace tangents synced with glTF 2.0, Blender, Unreal, and Unity. |
| **BVH / Spatial** | `parry3d` + custom SAH BVH4 | `0.31.x` | Low | Build binned-SAH BVH2 → BVH4 on CPU (`rayon`), upload to `wgpu` storage buffer for WGSL baking. Skip `embree4-rs` (DLL/SDK friction). |
| **Headless & GUI Renderer** | `wgpu` + `egui` / `eframe` + `winit` | `30.0` / `0.38` / `0.30` | Low | Surface-less headless DX12/Vulkan + optional interactive viewport window. Decoupled from `wiel_engine`'s `wgpu 24`. |
| **In-Process ML (Optional)** | `ort` (`directml` / `cuda`) | `2.0.0-rc.15` | Med | For lightweight fixed-graph models (delighting/upscaling/CLIP validation) on Windows DirectML. |

### 3.2 Clean System Boundaries
- **Rust Core Binary (`wiel_studio.exe`) — Always-On, 0 GB VRAM required**:
  - Asset IR, CLI/JSON-RPC/MCP, CSG (`manifold-rust`), SubD (`opensubdiv-rs`), decimation (`meshopt`), UV unwrapping (`xatlas`), `wgpu` compute GPU Baker, WGSL Layered Material Graph, Hard-Surface Pivot/Hinge/Rotor/Rail Detector, Voxel Heat Diffusion skinning fallback, Declarative Motion DSL + Two-Bone/FABRIK IK + Foot-Locking, glTF 2.0 + `.chr` exporter, Headless `wgpu` validator + interactive `egui` viewport.
- **Optional Local Python/CUDA Sidecar (`studio_ai_worker`) — Lazy JSON-RPC**:
  - Isolates PyTorch / `diffusers` / custom CUDA kernels for heavy neural models: Photo-to-3D (`TRELLIS.2-4B`, `TripoSG`, `MV-Adapter`), 3D Part Segmentation (`GeoSAM2`, `OmniPart`, `HoloPart`), Delighting (`Marigold-IID`, `StableDelight`), Neural Auto-Rigging (`MagicArticulate`, `UniRig`, `Puppeteer`), Video-to-Animation (`RTMPose + MotionBERT`, `AniMer+`), and Text-to-Motion (`MoMask + OmniControl`, `ProtoMotions`).

---

## 4. Phase-by-Phase Technical Architecture

### Phase 1: Core Architecture & Declarative Asset IR
- **Asset IR (`asset_ir.schema.json`)**: Strict `serde` + `schemars 1.0` schema representing a multi-part asset:
  - `AssetMeta`: `id`, `category` (`Vehicle | Aircraft | Firearm | Human | Animal | Prop`), `target_height_m` / `target_length_m`, `lod_budgets: [u32; 3]`, `up_axis: +Y`, `forward_axis: +Z`.
  - `PartNode`: hierarchical tree of independent parts (`chassis`, `windshield`, `wheel_fl`, `lightbar`, `main_rotor`, `slide`, `cylinder`), each with `transform`, `pivot`, `joint_spec` (`Fixed | Revolute | Prismatic`), `material_ref`, `mesh_source` (`NeuralRaw | Parametric | Kitbash | CsgOp`), and `symmetry_axis`.
  - `MaterialGraphRef` + `RigSpec` + `AnimationClipRef`.
- **Minimal Agent Command Surface (28 Atomic Operations)** via CLI & stdio JSON-RPC 2.0:
  - *Project/IR*: `doctor`, `docs`, `asset.init`, `asset.inspect`, `asset.set_meta`, `asset.export_glb`, `asset.export_chr`.
  - *Geometry/Parts*: `gen.image_to_3d`, `gen.multiview`, `part.segment`, `part.complete_amodal`, `part.replace_parametric`, `mesh.boolean`, `mesh.decimate`, `mesh.subdivide`, `mesh.symmetrize`, `mesh.set_pivot`.
  - *UV/Bake/Materials*: `uv.unwrap`, `bake.maps`, `tex.delight`, `mat.set_graph`, `mat.set_param`.
  - *Rig/Physics/Anim/VFX/QA*: `rig.auto`, `rig.hard_surface`, `phys.set_tissue`, `anim.from_video`, `anim.from_text`, `anim.from_dsl`, `anim.from_prompt_via_video`, `vfx.generate_flipbook`, `validate_and_render`.

### Phase 2: Photo-to-3D Pipeline & Clean Geometry (Anti-AI-Slop)
- **Commercial-Safe Tier-1 Neural Models**:
  - **Primary Photo-to-3D**: **TRELLIS.2-4B** (`microsoft/TRELLIS.2`, **MIT**, 24 GB VRAM; O-Voxel representation natively handles open/thin surfaces like Huey rotors, skids, windshields, trigger guards + PBR + Opacity).
  - **Lightweight Sharp Hard-Surface**: **TripoSG** (`VAST-AI-Research/TripoSG`, **MIT**, 8 GB VRAM) and **Step1X-3D** (`stepfun-ai/Step1X-3D`, **Apache-2.0**).
  - **Single-Photo → Multi-View**: **MV-Adapter** (`huanngzh/MV-Adapter`, **Apache-2.0**) for 4–6 sharp orthographic views preserving LAPD decals and firearm engravings.
  - **3D Part Splitting & Completion**: **Grounded-SAM-2 + GeoSAM2** (**Apache-2.0**) for text/click-prompted mesh face splitting with normal-angle crease snapping; **OmniPart** (**MIT**) for native part-aware generation; **HoloPart** (**MIT**) for amodal completion of occluded geometry (inner wheel barrels, revolver cylinder inside frame).
- **License Traps Excluded from Commercial Default**: `Hunyuan3D 2.1` (excludes EU/UK/South Korea), `PartField` / `PartPacker` (NVIDIA Non-Commercial), `PSHuman` default SMPL-X mode (Max Planck Non-Commercial).
- **Anti-AI-Slop Strategy by Category**:
  1. **Vehicles & Aircraft (LAPD Cruiser, UH-1 Huey)**: `MV-Adapter` → `TRELLIS.2-4B` / `OmniPart` → `GeoSAM2` split + `HoloPart` completion → **replace wheels, rotor blades, and landing skids with clean parametric/instanced meshes** (guaranteed circularity & exact pivots); solidify glass shells + insert lightweight modular cabin interior behind transparent glass.
  2. **Firearms (Revolver, Desert Eagle, Shotgun)**: Side-profile photo → `MV-Adapter` → `TripoSG` / `TRELLIS.2-4B` → `GeoSAM2` split (`frame`, `slide`/`cylinder`/`pump`, `trigger`, `hammer`) + `HoloPart` cap → enforce strict X-axis symmetry + replace barrel bores/cylinders with true geometric cylinders.
  3. **Realistic Humans (Female LAPD Officer, Male US Sheriff)**: **Never use pure full-body AI meshes** (melted faces, fused fingers, non-deforming soup). Start from **MPFB2 / MakeHuman CC0** parametric quad base meshes (clean face/hand edge loops + game rig, exported as pure-Rust morphable base templates — zero Blender runtime needed), project/bake photo facial & skin detail onto canonical UVs, and generate rigid tactical gear (Stetson/campaign hat, duty belt, badge, holster, radio, boots) individually via `TRELLIS.2`/`TripoSG` attached to skeleton bones.
  4. **Realistic Animals (Brown Horse)**: Clean CC0 equine quad base OR `MV-Adapter` + `TRELLIS.2-4B` neutral standing pose (guaranteeing 4 cleanly separated legs) → strip blobby AI mane/tail and replace with **alpha-tested hair cards** → auto-rig with `UniRig` (**MIT**) / `MagicArticulate` (**Apache-2.0**).

### Phase 3: UVs, GPU Baking in `wgpu`, Transparent Glass & Layered Editable Materials
- **UV Unwrapping**: `xatlas` via thin `cc`-only C shim + `mikktspace` tangents synced with glTF 2.0.
- **Headless `wgpu` Compute Baker** (~0.4–1.5 s for 4K 128-spp AO, zero-copy in VRAM for the Material Graph):
  1. Build binned-SAH BVH2 → 4-wide **BVH4** on CPU (`rayon`), upload to `wgpu` storage buffers.
  2. Rasterize low-poly UV G-Buffer (2×–4× supersampled) with a **continuous averaged-normal cage** and **Submesh-ID matching** (prevents doors baking onto fenders or gun slides onto frames).
  3. WGSL compute passes: Primary ray hit (**Tangent-Space Normal** `rgba16unorm`, **World Position**, **Material ID**, **High-Poly Curvature**) → Secondary cosine-weighted **AO + Bent Normal** (Sobol/R2 + IGN) and **Thickness** (`-N` rays for skin SSS) → Multi-scale Normal-Derivative **Curvature/Cavity** → **Jump Flood Algorithm (JFA)** UV seam dilation.
- **Realistic Transparent Glass & PBR Material Library**:
  - **Automotive / Huey Glass**: `KHR_materials_transmission = 0.92–0.98`, `KHR_materials_ior = 1.52` (glass) / `1.58` (polycarbonate), `roughness = 0.02–0.05`, `KHR_materials_volume` (`thicknessFactor = 0.006`, green/smoked `attenuationColor`), `KHR_materials_clearcoat`. Rendered in `wgpu` via Two-Pass HDR Scene Transmission + Schlick Fresnel + Beer-Lambert attenuation (with premultiplied-alpha fallback).
  - **Material Presets**: Metallic/two-tone LAPD automotive paint (`KHR_materials_clearcoat`), blued & parkerized gun steel, brushed stainless steel (`KHR_materials_anisotropy`), checkered walnut wood grips, pebbled holster leather, human skin (Pre-Integrated SSS + thickness + subtle sheen), and brown horse coat (`KHR_materials_sheen` + directional `KHR_materials_anisotropy` hair flow).
- **Delighting**: **Marigold-IID-Appearance** (**Apache-2.0**, 8–16 GB VRAM) + **StableDelight** to strip baked lighting/highlights from reference photos into clean Albedo/Roughness/Metallic.
- **Layered Editable PBR Material Graph (`studio_matgraph`)**:
  - Declarative JSON/Rust stack evaluated by WGSL compute in **<5 ms** (`Fill`, **OBB Box-Projected Decals** using baked World Position map for seam-free LAPD door shields/numbers, `Procedural` grime/scratches, optional `NeuralPbrBase` Layer 0).
  - Masks driven by `MaterialId`, `Curvature` (convex edge wear / concave cavities), `AO`, `WorldNormal` (top-down dust), and `PositionGradient` (ground-up mud).
  - Height-based blending + **Reoriented Normal Mapping (RNM)** + final Height-to-Normal Sobel pass.
  - Exposes high-level agent dials (`wear`, `dirt`, `damage`, `rust`, `wetness`) and 1-click presets (`factory_new`, `patrol_worn`, `battle_damaged`).

### Phase 4: Rigging, Video-to-Animation & Agent-Driven Natural Animation
- **Hard-Surface Auto-Rigging (Pure Rust, 0 VRAM)**:
  - Deterministic PCA + cylindrical RANSAC geometric analyzer for exact mechanical axes: wheel centers & axles (revolute), car door hinges (seam-edge revolute + `[0°, 70°]` limit), Huey main (`+Y`) & tail (`±X`) rotor shafts, revolver cylinder (`60°` indexed revolute) + swing-out crane hinge, and Desert Eagle slide rail (prismatic stroke).
- **Universal Organic Auto-Rigging (Neural + Pure-Rust Fallback)**:
  - Primary commercial-safe sidecar: **MagicArticulate** (**Apache-2.0**, ~4.6 GB VRAM) or **UniRig** (**MIT**, ~8 GB VRAM) — handles humans, quadrupeds (horses), and articulated assets. High-end tier: **SkinTokens** (**MIT**, 14+ GB) & **Puppeteer** (**Apache-2.0**).
  - Pure-Rust fallback: **Geodesic Voxel Binding / Voxel Heat Diffusion** (`128³–256³` voxel grid) for non-watertight/multi-part meshes.
  - **Deformation**: **Dual Quaternion Skinning (DQS)** in Studio viewport; automatic twist-bone insertion (`ForearmUpper`/`ForearmLower`) when exporting to LBS-only game engines (`wiel-engine` 13-bone `.chr` and glTF 2.0).
- **Video-to-Animation (Monocular RGB Video → BVH/GLB)**:
  - *Human (Commercial-Safe)*: **RTMPose/DWPose 2D → MotionBERT 3D** (**Apache-2.0**, no SMPL) + Rust analytic Two-Bone IK & automatic foot-locking pass.
  - *Human (Opt-in R&D / Licensed)*: **GVHMR** (best global world trajectory, non-commercial + SMPL).
  - *Quadrupeds (Horse Gallop/Trot Video)*: **AniMer+** (**MIT** code) + temporal smoothing + 4-hoof contact locking, OR **Puppeteer** (**Apache-2.0**, video-guided differentiable animation for *any* rigged mesh without SMAL).
- **Agent-Driven Natural Animation ("Tell the Agent Any Animation")**:
  - *Humanoid Text-to-Motion*: **MoMask + OmniControl** (**MIT**, 8–12 GB — supports exact spatial joint waypoints like *"draw revolver from holster at t=0.4s"*) + optional **ProtoMotions / MaskedMimic** (**Apache-2.0**, physics-simulated zero-footslide motion). Opt-in R&D: **HY-Motion 1.0**.
  - *Universal Declarative Motion DSL (Pure Rust)*: Author natural animations for **any** anatomy or machine using composable Cubic Hermite curves, 2nd-order spring-dampers, phase oscillators, and Two-Bone/FABRIK/CCD IK:
    - **Aliens & Dinosaurs**: digitigrade multi-joint legs, snapping inner jaw, dorsal tubes, counter-balancing whipping tails.
    - **Multi-Legged Creatures (Arachnids, Centipedes, Scarabs, Walkers)**: N-leg procedural gait generator (alternating tripod for 6-leg, metachronal travelling waves for 8+ legs) + per-foot terrain raycast planting IK.
    - **Tentacles (Giant Squids, Eldritch Monsters)**: continuous multi-segment FABRIK/XPBD chains + sinusoidal travelling waves + dynamic grab/coil/throw IK targets.
    - **Marine Creatures (Sharks, Fish, Rays, Sea Serpents, Squids)**: anguilliform, carangiform, thunniform, and rajiform undulatory swimming oscillators + pectoral/dorsal fin feathering + hydrodynamic drag.
    - **Robots & Mechs**: rigid joint limits, LookAt/Aim hydraulic piston constraints, servo overshoot damping, rotating turrets, recoil, and heavy stomp impulses.
    - **Hands & Fingers**: 15-bone-per-hand rig, procedural pose library (`grip`, `trigger`, `pinch`, `fist`, `open`, `reload`) + finger-wrap IK onto weapon grips and carried props.
    - **Faces & Expressions**: glTF 2.0 morph targets (`targets`, FACS blendshapes: brow, blink, sneer, roar, pain, visemes) + jaw/eyelid/eye-lookAt bones + audio-driven lip-sync.
    - **Vehicles, Aircraft & Horses**: horse walk/trot/gallop phase oscillators `[0.0, 0.15, 0.55, 0.70]` + hoof-clamp IK; Huey rotor RPM ramp + blade cone flex + banking; LAPD car suspension/steering/door bounce; Desert Eagle slide blowback + reload IK.
- **Opt-In Soft-Tissue & Secondary Physics (Powered by Our C17 XPBD Kernels — OFF by Default)**:
  - **Default**: Every mesh region starts `Rigid` (zero simulation cost). The AI agent explicitly enables physics only on chosen parts or vertex weight masks via `phys.set_tissue`.
  - **Supported Modes**:
    - `Chain`: dinosaur/alien tails, tentacles, capes, ponytails, straps, antennas (XPBD distance + bend constraints).
    - `JiggleBone`: fat zombie bellies, heavy cheeks, fleshy sacs, armor pouches, giant monster hanging organs (damped spring-mass + inertia transfer driven by unit jumps, landings, sprints, and hits).
    - `SoftVolume`: tetrahedral / distance+volume-preserving XPBD constraints for squishy or wobbling giant monster flesh and impact ripples.
  - **Agent-Configurable Tissue Parameters (`SoftTissueZone` in Asset IR)**: `stiffness` (`0.0..1.0` → XPBD compliance `α`), `damping`, `mass_kg`, `max_stretch`, `gravity_scale`, `inertia_transfer` (how strongly jumps/acceleration excite the tissue), `wind_scale`, and `collision_capsules` (prevents belly/tail/tentacle clipping into limbs/torso).
  - **Shared C17 SoA Kernel (`csrc/phys/soft.c`, `wk_soft_step`)**: Follows the exact zero-allocation SoA ABI of `csrc/wiel_kernels.h` (AVX2 / SSE2 / scalar + pure-Rust fallback), shared between `wiel-studio` and `wiel-rts`.
  - **Dual Export**:
    1. *Live Runtime (`extras.wiel_physics` in `.glb`)*: `wiel-rts` simulates the belly/tail/tentacles/giant-monster tissue live in C17 during gameplay (jumps, blasts, bullet hits).
    2. *Baked Secondary Motion*: `wiel-studio` runs the C17 XPBD solver offline and bakes the physical bounce/sway directly into standard glTF keyframes so any external engine gets the exact effect with zero runtime physics.
- **Optional `video_gen` Sidecar Module (Wan 2.2 / LTX-2.5 Local Default + Optional Muse Video 2 API)**:
  - `anim.from_prompt_via_video`: Generates a short fixed-camera reference clip from a prompt (e.g., horse galloping, creature lunging) → feeds it into Video-to-Animation → exports a clean rigged `.glb` animation.
  - `vfx.generate_flipbook`: Generates isolated fire/smoke/explosion/muzzle-flash clips on pure black → slices into 4×4 or 8×8 alpha sprite-sheet atlases for `wiel-engine` particles (+ optional synchronized SFX WAV).
- **glTF 2.0 & `wiel-engine` Export**:
  - Native `gltf-json` exporter with morph targets, shortest-arc quaternion hemisphere continuity, RDP keyframe pruning, and `extras.wiel_physics` metadata.
  - Automatic retargeter from SMPL / Mixamo / UniRig skeletons to `wiel-engine`'s 13-bone `.chr` skeleton (`BODY, HEAD, HIPS, RU, RFU, RF, LU, LFU, LF, LT, LS, RT, RS`).

### Phase 5: Closed Visual Loop & Automatic Validation (`validate_and_render`)
- **Headless `wgpu` Renderer (<100 ms/view)**:
  - **6-View Turnaround Contact Sheet**: Front, Back, Left, Right, Top, 3/4 Hero (plus close-up crop on face/cockpit/receiver).
  - **Diagnostic Views**: Wireframe overlay, Tangent/World Normal map, Binary Silhouette mask (IoU comparison against reference photo), UV checker, and Bone/Pivot/Joint-Limit sweep (`min / mid / max`).
- **Deterministic JSON Validation Report**:
  - Manifold & watertight check (non-manifold edges, boundary holes, degenerate triangles).
  - Consistent outward normal winding check.
  - Triangle & vertex budget check (`LOD0`, `LOD1`, `LOD2`, plus `wiel-engine` `u16` <= 65,535 vert limit warning).
  - Real-world physical scale in meters & grounded `Y = 0` check (e.g. LAPD cruiser ~4.9 m long, Huey ~17.4 m rotor span, humans ~1.72–1.82 m, horse ~1.60 m at withers).
  - Material naming, PBR extension validity, and pivot/joint axis verification.

---

## 5. The 8 Benchmark Hero Assets (Proof of Realistic Quality)

Every phase is validated against these 8 concrete assets — spanning vehicles, aircraft, firearms, realistic humans, and a quadruped animal:

| # | Asset ID | Category | Real-World Scale | Key Functional Parts & Pivots | Key Materials | Target Animations | LOD0 Budget |
|---|---|---|---|---|---|---|---|
| 1 | `lapd_cruiser` | Vehicle | `4.95 m` L × `1.92 m` W | `chassis`, `interior`, `windshield`, `side_windows`, `wheel_{fl,fr,rl,rr}` (revolute + front steer), `door_{fl,fr,rl,rr}` (hinge), `lightbar` | Two-tone LAPD clearcoat paint, transparent glass (`IOR 1.52`, `transmission 0.95`), emissive red/blue lightbar, rubber tread, chrome trim | Wheel roll, front steer, brake-dive suspension, door open/close, siren flash | ≤ 35k tris |
| 2 | `uh1_huey` | Aircraft | `12.7 m` hull / `14.6 m` rotor | `fuselage`, `cabin_interior`, `canopy_glass`, `main_rotor` (`+Y` revolute), `tail_rotor` (`+X` revolute), `skids`, `sliding_door_{l,r}` (prismatic) | Olive drab / police matte metallic paint, polycarbonate canopy glass (`IOR 1.58`), heat-blued turbine exhaust, worn metal edges | Rotor spin-up/idle/flight, blade cone flex, banking, sliding cabin doors | ≤ 45k tris |
| 3 | `revolver` | Firearm | `0.28 m` L | `frame`, `cylinder` (`60°` indexed revolute), `crane` (swing-out hinge), `hammer` (revolute), `trigger` (revolute), `grip` | Blued or brushed stainless steel (`anisotropy`), checkered walnut wood grip | Fire + recoil, double-action hammer/trigger/cylinder index, swing-out reload | ≤ 8k tris |
| 4 | `desert_eagle` | Firearm | `0.27 m` L | `frame`, `slide` (prismatic blowback), `barrel`, `hammer`, `trigger`, `magazine` (prismatic drop) | Brushed chrome / matte black oxide steel, textured polymer grip | Fire + slide blowback, empty slide-lock, mag drop & reload | ≤ 8k tris |
| 5 | `shotgun` | Firearm | `1.02 m` L | `receiver`, `barrel_tube`, `forend_pump` (prismatic), `bolt`, `trigger`, `stock` | Parkerized steel, oiled walnut or polymer stock/forend | Fire + recoil, pump rack cycle, shell-by-shell port load | ≤ 10k tris |
| 6 | `lapd_officer_f` | Human | `1.70 m` H | CC0 parametric female base + 13-bone `.chr` / full humanoid rig + modular gear (`duty_belt`, `holster`, `badge`, `radio`, `boots`, `sunglasses`) | Pre-Integrated Skin SSS, navy LAPD twill uniform, leather belt/boots, brass badge | Idle breath, tactical walk/run, draw pistol, ADS aim/fire, radio call, video-mocap clip | ≤ 25k tris |
| 7 | `us_sheriff_m` | Human | `1.82 m` H | CC0 parametric male base + 13-bone `.chr` / full humanoid rig + modular gear (`stetson_hat`, `star_badge`, `duty_belt`, `holster`, `boots`) | Pre-Integrated Skin SSS, tan sheriff twill + brown trousers, felt campaign/Stetson hat, leather, brass star | Idle, patrol walk, shotgun/revolver stance, mount/dismount, video-mocap clip | ≤ 25k tris |
| 8 | `brown_horse` | Animal | `1.60 m` withers / `2.40 m` L | Equine quad mesh + quadruped skeleton (`UniRig`/`MagicArticulate`) + alpha hair-card `mane` & `tail` + optional `saddle`/`bridle` | Bay/chestnut coat (`sheen` + `anisotropy` hair flow), dark hooves, leather tack | Idle graze/head-toss, walk, trot, transverse gallop, rear-up, video-to-anim (`AniMer+`) | ≤ 28k tris |

---

## 6. `wiel-rts` Integration Plan: `MODEL SHOWCASE` Map & `3D STUDIO` Menu Button

### 6.1 `MODEL SHOWCASE` Map (`MapId::ModelShowcase`)
Follows the exact architecture of `MapId::AnimLab` (`src/game/world/anim_lab.rs` + `src/game/anim_lab.rs`) with live `.glb` hot-reload from `assets/studio/`:

- **Files to add/modify**:
  1. `src/game/ids.rs`: Add `ModelShowcase = 27`, bump `Custom = 28`, wire into `MapId::next()` (between `AnimLab` and `PhysicsLab`) and `MapId::label()` (`"MODEL SHOWCASE"`).
  2. `src/game/mapcard.rs`: Add card (`"LAB"`, `"Studio showroom for hero GLB assets with live hot-reload from 3D Studio."`).
  3. `src/game/world/model_showcase.rs` *(new)* + `src/game/world.rs`: `48 × 48 m` flat `TerrainLab` showroom with:
     - **Center Hero Turntable `(0, 0)`**: 5×5 m dark slate plinth + 3-point photography `SpillLight` rig.
     - **North Row (`z = -9.5`)**: 3 bays for `lapd_officer_f`, `us_sheriff_m`, `brown_horse`.
     - **East Wing (`x = +15.0`)**: 2 vehicle bays for `lapd_cruiser` (6×3.2 m) and `uh1_huey` (14×6.5 m helipad with rotor clearance).
     - **West Wing (`x = -12.0`)**: 3 waist-high firearm pedestals (`revolver`, `desert_eagle`, `shotgun`, shown at 2.5× display scale + 1:1 reference).
     - **South Comparison Bay (`z = +16.0`)**: Existing procedural `Officer`, `PoliceCar`, `Helicopter`, `WeaponRevolver`, `WeaponPistolFine`, `WeaponShotgun` side-by-side for direct visual A/B comparison.
  4. `src/game/model_showcase.rs` *(new)* + `src/game/mod.rs`: Interactive controller (`1-8` focus hero bay, `H` toggle spin, `Q/E` manual yaw, `R` force reload, `T` Day/Sunset/Night, `C` camera) + 0.5 s file-mtime hot-reload polling calling `renderer.set_meshes(&self.workshop.meshes)` on 8 reserved dynamic slots at the end of `models.rs::build_all_meshes()`.
  5. `src/game/lighting.rs`, `src/game/graphics.rs`, `src/game/zombie.rs`: Clear studio lighting, `0.22` floor sheen, peaceful no-wave map.
  6. `src/main.rs` & `src/game/console.rs`: Reassign `"showcase" | "models" | "gallery"` to `MapId::ModelShowcase` (keeping `"gfxlab"` and `"animlab"` distinct) + agent console commands (`showcase bay <name>`, `showcase spin on|off`, `showcase yaw <rad>`, `showcase reload`, `showcase dir <path>`).

- **Engine Interop & Upgrade Path (`wiel-engine` v0.1.11 → v0.1.12+)**:
  - *Works Today (v0.1.11)*: Hot-reloading `.glb` meshes into `Renderer::set_meshes` with a thin game-side glTF loader that bakes node transforms, reads `COLOR_0` or `baseColorFactor`, and maps all engine materials (`MAT_PLAIN`, `MAT_GUNMETAL`, `MAT_ANODIZED`, `MAT_MOLDED`, `MAT_TWILL`, `MAT_GLOW`, `MAT_GLAZED_CERAMIC`), keeping each mesh slot ≤ 65,535 verts (`u16` limit) and splitting rotating rotors/wheels into sub-slots.
  - *Next Engine Upgrade (`wiel-engine` v0.1.12+)*: Add full UV-mapped PBR texture support (`baseColorTexture`, `normalTexture`, `metallicRoughnessTexture`), true transmissive glass pass (`KHR_materials_transmission` + `ior` + `clearcoat`), `u32` indices for hero assets, and runtime glTF skinned mesh/animation playback so Studio `.glb` exports drop into `wiel-rts` with 100% PBR fidelity.

### 6.2 `3D STUDIO` Menu Button (`src/game/menu.rs` + `src/game/studio_launch.rs`)
- Add `Item::Studio` (`"3D STUDIO"`, `Icon::Chip`) and `MenuAction::LaunchStudio` to both `FRONT` (main menu, 6 rows) and `PAUSE` (pause menu, 10 rows with slightly tightened pitch so `the_rows_stay_on_the_screen` test stays green).
- Clicking `3D STUDIO` calls `studio_launch::spawn(&export_dir)`:
  1. Looks up `WIEL_STUDIO_BIN` env var → sibling `wiel_studio.exe` next to `current_exe()` → `target/{iter,release,debug}/wiel_studio.exe` → `PATH`.
  2. Spawns detached: `Command::new(bin).arg("--export-dir").arg(&export_dir).spawn()`.
  3. On failure, displays an amber warning plate in the menu (`"3D STUDIO NOT FOUND — BUILD WITH: CARGO BUILD -P WIEL_STUDIO"`).

---

## 7. Sequenced Execution Roadmap

| Milestone | Scope | Concrete Deliverable |
|---|---|---|
| **M0 — Showcase Map, Menu Button & Workspace Skeleton** | Add `MapId::ModelShowcase` (8 bays + hot-reload), `3D STUDIO` menu button, and `crates/wiel_studio/` workspace crate with `wiel_studio doctor`, `docs`, and minimal `egui`+`wgpu` window. | Open `wiel_rts`, click `3D STUDIO` to launch `wiel_studio.exe`, enter `MODEL SHOWCASE`, drop a `.glb` and see it hot-reload live. |
| **M1 — Phase 1 + Phase 5 Core (IR + Headless `wgpu` QA)** | Implement `asset_ir.schema.json` (`schemars 1.0`), `gltf-json` GLB packer, stdio JSON-RPC CLI, and headless `wgpu` `validate_and_render` (6-view turnaround + wireframe/normal/silhouette + JSON metrics). Retire `tools/vgpu-lab/`. | Single command compiles a multi-part IR to `.glb` and outputs 6-view PNG sheet + JSON pass/fail report in <500 ms. |
| **M2 — Vertical Slice: Hard-Surface `lapd_cruiser` (Phases 2–4)** | Wire `studio_ai_worker` (`MV-Adapter` + `TRELLIS.2-4B` + `GeoSAM2` + `HoloPart`), `manifold-rust` + `meshopt`, `xatlas` + `wgpu` Compute Baker, `MaterialGraph` (LAPD decals + transparent glass + wear presets), and Rust wheel/door pivot detector. | Photo of an LAPD cruiser → separated chassis/transparent glass/4 wheels/lightbar → rigged `.glb` with `factory_new`/`battle_damaged` switch → live in `MODEL SHOWCASE`. |
| **M3 — Remaining Hard-Surface Hero Assets** | Run & refine vertical slice on `uh1_huey`, `revolver`, `desert_eagle`, and `shotgun` (prismatic slide/pump, indexed cylinder, rotor shafts, gun-steel PBR library). | All 5 hard-surface hero `.glb`s passing visual QA and live in `MODEL SHOWCASE`. |
| **M4 — Realistic Humans, Creatures, Universal Animation & C17 Soft-Tissue Physics** | Integrate MPFB2 CC0 parametric human morph bases + modular gear fitting (`lapd_officer_f`, `us_sheriff_m`), horse pipeline (`brown_horse` + alpha hair cards), `MagicArticulate`/`UniRig`, Declarative Motion DSL (aliens, N-legged, tentacles, marine, robots, 15-bone hands, FACS faces/morphs), opt-in C17 XPBD soft-tissue physics (`wk_soft_step`, default OFF: tails, fat zombie bellies, giant monster flesh, live + baked export), Video-to-Animation (`RTMPose+MotionBERT`, `AniMer+`/`Puppeteer`), Text-to-Motion (`MoMask+OmniControl`), optional `video_gen` (`Wan 2.2`/`LTX-2.5`/Muse Video 2 flipbooks), and `wiel-engine` `.chr` retargeter. | All 8 hero assets + arbitrary aliens/tentacles/marine/robots/hands/faces realistic, rigged, naturally animated with optional C17 soft-tissue physics, and viewable in `MODEL SHOWCASE`. |
| **M5 — Engine PBR Upgrade & Repo Extraction** | Upgrade `wiel-engine` to render full textured PBR + transmissive glass + glTF skins from Studio `.glb`s; extract `crates/wiel_studio/` into its own standalone Git repository. | `wiel-studio` lives in its own repo; `wiel-rts` launches it seamlessly via `3D STUDIO`. |
