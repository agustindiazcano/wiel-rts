# Texture Design Patch Sections (Drop-In Spec for `docs/TEXTURE_DESIGN.md`)

- **Target repository**: `wiel-rts` (game repo). Renderer, shader, and GPU pipeline work belongs to `wiel-engine` and is tracked as engine requests rather than implemented here.
- **Scope**: Design specification, validation gates (tour or benchmark per item), and rollback paths only. No source code is included.
- **Verification note**: Symbols and paths present in `docs/TEXTURE_DESIGN.md` are referenced directly. Proposed engine shader files, new functions, and proposed tour scripts that have not been verified in this repo checkout are tagged `[unverified/proposal]`.

---

## (a) P7 Revised: Water-Coupled Atmospheric Haze and Shoreline Mist

### Ownership Split
- **Engine (`wiel-engine` request)**: Expose sky/horizon irradiance and `WaterPalette` scatter coupling inside `height_fog` (`air()`), rain fog desaturation, shoreline mist attenuation term, and optional High/Ultra froxel volumetric fog toggle.
- **Game (`wiel-rts`)**: Wire `ATMOSPHERE HAZE` (`src/game/graphics.rs`) controls to active map `WaterPalette` and weather state, plus add validation tour shots.

### Design Specification
1. **Existing baseline**: `ATMOSPHERE HAZE` (`src/game/graphics.rs`) already drives engine `height_fog` (`air()`). The remaining visual gap is horizon discontinuity between water and sky plus missing shoreline mist.
2. **Sky and WaterPalette coupling**: Drive `height_fog` in-scatter color from dynamic time-of-day sky irradiance and the active `WaterPalette` scatter tint using lightweight, low-resolution atmospheric LUTs with real-time multiple-scattering approximation ([Hillaire 2020, EGSR / CGF 39(4)](https://diglib.eg.org/items/8a3e5350-18b3-46bd-9274-3add5af88c75)). This avoids heavy 4D LUT rebuild stalls and scales down to Intel UHD 620 and WebGL2.
3. **Rain fog coupling**: Desaturate fog color toward luminance and increase extinction density proportionally with `rain_intensity` ([Lagarde 2013, Water drop 2b](https://seblagarde.wordpress.com/2013/01/03/water-drop-2b-dynamic-rain-and-its-effects/)).
4. **Analytical shoreline mist**: Add a localized shoreline mist/spray density band parameterized by `water_depth` and `world_y - water_level` so breaking surf and shallow edges read with atmospheric depth without requiring a volumetric pass on iGPU tiers.
5. **Volumetric froxel fog (optional High/Ultra dGPU only)**: Unified frustum-aligned froxel volumetric fog (Wronski 2014, [AC4: Black Flag GDC 2014 PDF](https://bartwronski.com/wp-content/uploads/2014/03/ac4_gdc.pdf)) is gated strictly to High/Ultra discrete GPU tiers; Toaster, UHD 620, and WebGL2 stay on analytical `height_fog` + shoreline mist.

### Validation
- **Visual tour**: Extend `sandbox/water_styles_tour.txt` (or add `sandbox/p7_haze_shore_tour.txt` `[unverified/proposal]`) capturing dawn, noon, storm/rain, and horizon-level sea cameras across CLEAR, ATLANTIC, and GLACIAL palettes to verify seamless sea-to-sky blending and visible shore mist.
- **Benchmark**: Fixed-route GPU frame time delta on Intel UHD 620 must stay within +0.25 ms over baseline `height_fog` on Medium/High; froxel pass profiled separately on dGPU Ultra.

### Rollback
- Revert `height_fog` in-scatter source to the existing static sky/map fog color in `src/game/graphics.rs` and disable the shoreline mist and froxel toggles via graphics tier flags; zero saved-map format changes are required.

---

## (b) Section 12 Replacement: 3-Tier Proportional Research and Verification Policy

### Ownership Split
- **Game (`wiel-rts`) & Engine (`wiel-engine`)**: Shared documentation governance rule replacing the flat "2-3 primary sources for every item" requirement in Section 12 of `docs/TEXTURE_DESIGN.md`.

### Design Specification
Classify every planned change by **reversibility and switching cost** (One-Way Door vs. Two-Way Door decisions, [Dotwork Glossary](https://dotwork.com/glossary/strategic-planning/one-way-vs-two-way-door-decisions); immutable Architectural Decision Records, [Nygard 2011](https://www.cognitect.com/blog/2011/11/15/documenting-architecture-decisions) and [AWS Prescriptive Guidance ADR Process](https://docs.aws.amazon.com/prescriptive-guidance/latest/architectural-decision-records/adr-process.html)):

| Tier | Decision Class & Examples | Required Artifact | Minimum Evidence & Verification |
| :--- | :--- | :--- | :--- |
| **Tier 1 (One-Way Door / High Risk)** | Engine shaders, PDEs/FFT water, refraction depth-guard, impostor/LOD architecture (P8), compression format changes, cross-backend WebGPU/WebGL2 contracts | Short immutable ADR + design section | **2-3 primary English sources** (papers, GDC/SIGGRAPH talks, engine docs) + **fixed-route benchmark on Intel UHD 620** + rollback path |
| **Tier 2 (Partially Reversible / Moderate Risk)** | Offline Python tools (`tools/textures/image_proc_gen.py`, `tools/textures/pack_textures.py`), baker presets, channel-packing schemas, new runtime toggles | Mini design note in doc or PR | **1 primary reference** + automated sanity test or lab tour validation |
| **Tier 3 (Two-Way Door / Low Risk)** | New `Ground` brush in `src/game/custom.rs`, `WaterPalette` tuning, visual presets, camera tour additions | 1-line rationale in commit/doc | **Visual tour check** (`sandbox/texture_lab_tour.txt`, `sandbox/water_styles_tour.txt`, `local_water_tour.txt`); no primary-source bibliography required |

### Validation
- **Process audit**: Verify that every newly claimed item in `PENDING.md` declares a Tier (`T1`, `T2`, or `T3`) and meets only that tier's checklist before closing.

### Rollback
- Restore the prior Section 12 text in `docs/TEXTURE_DESIGN.md`; purely documentary change with zero runtime impact.

---

## (c) Mandatory Gate P8-0: Impostor Unification Before Any Third Atlas

### Ownership Split
- **Engine (`wiel-engine` request)**: Hemi-octahedral impostor shader, 2-texture atlas layout (`Albedo+Alpha`, half-res `Normal+Depth`), real-time sun/shadow/fog integration, and Interleaved Gradient Noise (IGN) LOD cross-fade.
- **Game (`wiel-rts`)**: Audit and retirement plan for legacy 5-view panels in `far.rs`, asset baker presets, and RTS/FPS camera-pitch validation tours.

### Design Specification
Do not introduce a third general impostor atlas while engine octahedral impostors and legacy 5-view panels (`far.rs`) coexist. Execute **Gate P8-0** first to evaluate unifying all far-LOD assets onto **hemi-octahedral impostors** ([Ryan Brucks, ShaderBits 2018](https://shaderbits.com/blog/octahedral-impostors); [UE 5.9 Impostor Baker Plugin](https://dev.epicgames.com/documentation/unreal-engine/impostor-baker-plugin-in-unreal-engine); [Amplify Impostors Unified Shader Mode](https://wiki.amplify.pt/index.php?title=Unity_Products:Amplify_Impostors/Custom_Baking)):

1. **Verification hypothesis (RTS + FPS camera fit)**: Legacy 5-view horizontal panels break down at steep oblique/top-down RTS pitch angles (exposing thin cross-sections and seam pops) and incur roughly 8x higher geometry/overdraw (multiple overlapping masked quads vs. 1 cutout card). Hemi-octahedral mapping covers 0-90 deg elevation smoothly with doubled angular density above the horizon.
2. **Minimal 2-texture PBR packing**: Pack `Albedo + Alpha` (BC7 on WebGPU, BC3 on WebGL2; 4x4 block-aligned tile padding to prevent mipmap bleed) and half-resolution `Normal + Depth` so impostors receive real-time directional sunlight, shadow maps, and P7 `height_fog` identically to static meshes.
3. **LOD transition without popping**: Use **Interleaved Gradient Noise (IGN)** dithered LOD cross-fading ([Jorge Jimenez, SIGGRAPH 2014](https://www.iryoku.com/next-generation-post-processing-in-call-of-duty-advanced-warfare/); [demofox 2022](https://blog.demofox.org/2022/01/01/interleaved-gradient-noise-a-different-kind-of-low-discrepancy-sequence/)) when TAA is enabled, or a short animated cross-fade when TAA is off.
4. **Fragmentation guard**: Mixing incompatible compression formats or mismatched mip flags in one shared atlas forces uncompressed RGBA32 fallbacks (4x VRAM) and dropped lower mip levels ([Unity PackTextures Docs](https://docs.unity.com/en-us/engine/6000.5/script-reference/unityengine/texture2d/packtextures)). Unify format and frame grid (e.g., 8x8 or 12x12) per atlas class before batching.

### Validation
- **Visual tour**: Create `sandbox/impostor_unification_tour.txt` `[unverified/proposal]` sweeping camera pitch from 5 deg (FPS eye-level) to 75 deg (RTS top-down) across dense forests/props comparing `far.rs` 5-view panels vs. hemi-octahedral cards, checking silhouette stability, lighting parity, and LOD cross-fade.
- **Benchmark**: Measure triangle count, overdraw, VRAM (MB per 12 asset types), and UHD 620 frame time before approving retirement of `far.rs` 5-view panels or expansion to a shared atlas.

### Rollback
- Keep `far.rs` 5-view panel rendering behind a feature toggle until Gate P8-0 passes both RTS-pitch visual QA and UHD 620 memory/frame benchmarks; if hemi-octahedral shows unacceptable close-range parallax distortion, raise LOD swap distance or keep 5-view fallback for affected props.

---

## (d) P5 and P6 Decoupled From P3 (Non-Blocking Fallback Contract)

### Ownership Split
- **Engine (`wiel-engine` request)**: Analytical P5 rain-ripple/puddle shader, analytical P6 shoreline wetness shader, and optional additive P3 height-field grid (`h_p3(x, z)`).
- **Game (`wiel-rts`)**: Weather intensity controls, per-ground porosity defaults, and shoreline/rain validation tours.

### Design Specification
P3 (2D dynamic height-field simulation for wakes/splashes, [Müller GDC 2008 PDF](https://media.gdcvault.com/gdc08/slides/S6509i1.pdf); CFL/Nyquist limits in [Jeschke et al. 2018 PDF](https://pub.ista.ac.at/group_wojtan/projects/2018_Jeschke_WaterSurfaceWavelets/WaterSurfaceWavelets.pdf)) carries the highest stability and UHD 620 bandwidth risk and may slip or be trimmed. P5 and P6 must therefore ship independently:

1. **P5 without P3 (Rain Ripples and Puddles)**: Sample a pre-baked `CircleMap` texture across 4 time-shifted, frequency-multiplied layers in world XY, masked by upward surface normal and `rain_intensity`, combined with a dual flood-level puddle mask (heightmap cracks from `mat_normal_height.a` + vertex-color puddles) that drives `F0 -> 0.02`, low roughness, and flattened upward normals ([Lagarde 2013, Water drop 2b](https://seblagarde.wordpress.com/2013/01/03/water-drop-2b-dynamic-rain-and-its-effects/)). Zero simulation grid required.
2. **P6 without P3 (Analytical Shoreline Wet Band)**: Drive `shore_wet` analytically from `world_y - water_level` compared against the active wave-crest envelope plus a temporal drying decay curve; apply physically based porosity darkening and wet roughness clamping ([Lagarde 2013, Water drop 3b](https://seblagarde.wordpress.com/2013/04/14/water-drop-3b-physically-based-wet-surfaces/)).
3. **Additive P3 Hook (When P3 Lands)**: P3 attaches without rewriting P5 or P6 by replacing the static crest envelope in P6 with `water_level + h_p3(x, z)` and allowing footsteps/hulls inside puddles to stamp localized impulses into the P3 ring.

### Validation
- **Visual tour**: Run `local_water_tour.txt` and `sandbox/water_styles_tour.txt` (plus a rain/shore toggle tour `sandbox/p5_p6_decoupled_tour.txt` `[unverified/proposal]`) with P3 explicitly OFF to confirm ripples, puddles, and wet shorelines render cleanly on WebGPU and WebGL2.
- **Benchmark**: Verify P5 + P6 analytical pass adds <= 0.4 ms on Intel UHD 620 with zero ping-pong sim texture allocations.

### Rollback
- Disable P5/P6 via scalar uniforms (`rain_intensity = 0`, `shore_wet_enable = 0`); if P3 fails CFL stability or exceeds UHD 620 budget, disable P3 independently while keeping P5 and P6 active.

---

## (e) Repository Session Protocol (`PENDING.md` and `LASTCONTEXT.md`)

### Ownership Split
- **Session Owner (`wiel-rts` workflow)**: Documentation-only agents do not edit `PENDING.md` or `LASTCONTEXT.md`; the session owner executes these checkpoints at start and close of every work item.

### Design Specification
1. **Item start**: Register the active item ID (`P0`-`P12` or texture/VFX item), its Section 12 Tier (`T1`/`T2`/`T3`), target repo (`wiel-engine` vs `wiel-rts`), and required tour/benchmark in `PENDING.md`.
2. **Item close**: Record exact verified tour captures, UHD 620 / dGPU timing numbers, any activated fallback (such as P5/P6 running without P3), and the next gate in `LASTCONTEXT.md`, then update item status in `PENDING.md`.

### Validation
- PR / session-close checklist confirms matching entries in `PENDING.md` and `LASTCONTEXT.md` before moving to the next roadmap item.

### Rollback
- Not applicable (pure workflow discipline); revert doc section if repo session protocol changes in `AGENTS.md`.

---

## (f) Five SOTA Upgrades to Sections 1-7 of `docs/TEXTURE_DESIGN.md`

### f.1 Section 1: Biplanar 2-Tap Projection, Whiteout/RNM Normals, Specular AA, Hex-Tiling and BC7/BC3
- **Ownership**: `wiel-engine` (shader projection, Specular AA, hex-tiling, BC7 decode); `wiel-rts` (`tools/textures/pack_textures.py` BC7/BC3 dual packing and `sandbox/textures_tour.txt`).
- **Design**:
  1. **Biplanar 2-tap projection**: Replace 3-tap triplanar box projection with 2-tap biplanar selection (`max` and `median` normal axes, ~33% bandwidth reduction across the two 512x512 arrays, Inigo Quilez 2020; corroborated in [Gamba 2026](https://medium.com/@francescogamba3D/biplanar-mapping-in-unity-two-fetches-instead-of-three-72eb2ad17396)). Compute `dpdx`/`dpdy` in uniform control flow before axis selection and sample via `textureSampleGrad` to satisfy [W3C WGSL](https://www.w3.org/TR/WGSL/) derivative uniformity and eliminate seam mip artifacts.
  2. **Triplanar/biplanar normal blending**: Use **Whiteout** (default for UHD 620) or **RNM (Reoriented Normal Mapping)** with explicit `axisSign` U-flip correction ([Ben Golus 2017](https://bgolus.medium.com/normal-mapping-for-a-triplanar-shader-10bf39dca05a)) instead of naive swizzle/add or UDN.
  3. **Specular AA**: Combine offline mip-chain Toksvig normal variance ([Toksvig 2005](https://www.tandfonline.com/doi/abs/10.1080/2151237X.2005.10129203)) with **Improved Geometric Specular AA** (`kappa = 0.18`, [Tokuyoshi & Kaplanyan, JCGT 2021 PDF](https://www.jcgt.org/published/0010/02/02/paper.pdf)) to eliminate 512px specular shimmering during RTS camera pans.
  4. **Hex-tiling anti-tiling**: Apply [Mikkelsen (2022) Practical Real-Time Hex-Tiling (JCGT PDF)](https://jcgt.org/published/0011/03/05/paper.pdf) strictly on the dominant/top terrain plane or close-to-mid distance bands (never stacked unconditionally with 3-tap triplanar, which multiplies to 18 fetches/layer).
  5. **Compression**: Pack `assets/textures/hd_pack.wtx` as **BC7** for WebGPU (+2-4 dB PSNR at the exact same 8 bpp footprint as BC3, [PicLab 2026](https://piclab.click/en/articles/image-format-for-games/)) and maintain **BC3** fallback for WebGL2, because Windows WebGL2 lacks `EXT_texture_compression_bptc` ([MDN BPTC](https://developer.mozilla.org/en-US/docs/Web/API/EXT_texture_compression_bptc)).
- **Validation**: A/B capture with `sandbox/textures_tour.txt` and `sandbox/texture_lab_tour.txt` (inspecting negative-axis normal lighting, specular shimmer during camera pan, and UHD 620 bandwidth delta).
- **Rollback**: Toggle back to 3-tap triplanar, disable hex-tiling/Specular AA flags, and fall back to embedded BC3 `hd_pack.wtx`.

### f.2 Section 2: Zero-Fetch Height-Based Terrain Blending
- **Ownership**: `wiel-engine` (terrain fragment blend math); `wiel-rts` (height normalization across layers in `tools/textures/pack_textures.py` and `Land::vertex` weight inspection).
- **Design**: Keep `Land::vertex` `[1, 2, 1]` two-material weights, but modulate them in the terrain fragment shader using the already-packed height channel `mat_normal_height.a` for crisp transitions between rock, mud, sand, and alien veins at zero extra texture fetches and <1-2% frame cost ([Sinitsyn 2026](https://medium.com/@sinitsyndev/removing-the-4-layer-limit-for-height-based-blending-in-unity-terrain-urp-c0ba85444f58); [Shaderic Heightmap Blending](https://www.shaderic.com/projects/heightmap_blending/)). Normalize height contrast per layer so flat height maps do not degenerate back to linear fades.
- **Validation**: Visual check on multi-brush border slopes in `sandbox/texture_lab_tour.txt` and a custom painted map comparing linear vs. height-modulated seams.
- **Rollback**: Set height-blend contrast factor to linear fallback (`depth -> 1.0`) in shader uniform; no `paint.r8` or vertex format changes.

### f.3 Sections 3 and 7: Procedural Anisotropic Coherence and Offline Single-Image PBR
- **Ownership**: `wiel-rts` (`tools/textures/image_proc_gen.py` and `assets/textures/library/`).
- **Design**:
  1. **Root cause of washed-out ribs**: Random Phase Noise (FFT magnitude + uniform random phase) destroys phase coherence where macroscopic ribs and strata live ([Galerne et al. PDF](https://perso.telecom-paristech.fr/gousseau/random_phase.pdf)). Add **Procedural Phasor Noise** ([Tricard et al., SIGGRAPH 2019 / Inria HAL](https://inria.hal.science/hal-02118508/)) or **Sparse Gabor Convolution** ([Lagae et al., SIGGRAPH 2009](https://www.cs.kuleuven.be/~graphics/publications/LLDD09PNSGC/)) as the anisotropic generator mode.
  2. **Root cause of flat normals**: Luminance Sobel confounds albedo edges and baked shadows with geometric height. Replace Sobel-on-luminance in `derive_pbr_maps()` for shaded references with offline **DeepBump** ([GitHub HugoTini/DeepBump](https://github.com/HugoTini/DeepBump)) or **Marigold-IID-Appearance v1.1 + Surface Normals v1.1** ([GitHub prs-eth/marigold](https://github.com/prs-eth/marigold); [arXiv:2505.09358](https://arxiv.org/abs/2505.09358)) prior to neutral-albedo centering and 512x512 packing.
- **Validation**: Regenerate the 10 library bases, inspect `contact_sheet.png` and `texlab_pom_closeup.png` via `sandbox/texture_lab_tour.txt`, and verify directional rib continuity and POM relief depth on the north monoliths.
- **Rollback**: Keep `spectral` and Sobel paths selectable via CLI flags in `tools/textures/image_proc_gen.py` and retain previous `library.json` outputs until QA passes.

### f.4 Sections 5 and 6: Multi-Cascade Water Parity, Local Bodies, Depth-Guarded Refraction and Underwater Exit
- **Ownership**: `wiel-engine` (FFT cascades, TMA spectrum, LEADR/Bruneton roughness mapping, Water Mask, two-read depth guard, inside-medium underwater pass); `wiel-rts` (`src/game/custom/water.rs` `WaterPalette` and `Body` controls, `sandbox/water_styles_tour.txt`, `local_water_tour.txt`).
- **Design**:
  1. **Multi-cascade TMA FFT**: Use Horvath (2015) TMA shallow-water attenuation ([EncinoWaves Reference](https://github.com/blackencino/EncinoWaves)) split across **2-3 incommensurate cascades** (e.g., 256x256 primary swell + 128x128 ripples in `rgba16float` on WebGPU; pure sum-of-Gerstner fallback on WebGL2) to eliminate tiling while staying inside Intel UHD 620 budgets.
  2. **Distance roughness**: Fold unresolved sub-pixel wave slope variance into GGX roughness ([Bruneton et al. 2010](https://maverick.inria.fr/Publications/2010/BNH10/index.html); [Dupuy et al. 2013 LEADR](https://www.semanticscholar.org/paper/Linear-efficient-antialiased-displacement-and-Dupuy-Heitz/a2a5e28ef704cb554a553a96e348c42ed335762d)) to stop horizon aliasing at RTS altitudes.
  3. **Per-body parity without per-body FFT**: Share the global simulation cascades across up to 128 local `Body` instances, driving per-body optical parameters from `WaterPalette` plus a per-body swell attenuation mask (modeled on [Unity HDRP Water Mask](https://docs.unity3d.com/Packages/com.unity.render-pipelines.high-definition@14.0/manual/WaterSystem-Properties.html)).
  4. **Two-read depth-guarded refraction**: When `background_depth(distorted_uv) - surface_depth < 0`, reset `uv = screen_uv` **and re-sample `background_depth`** before Beer-Lambert absorption to prevent foreground tint halos ([Catlike Coding 2018](https://catlikecoding.com/unity/tutorials/flow/looking-through-water/)). Keep the depth guard at full resolution even if refracted scene color runs half-res on UHD 620.
  5. **First-person underwater exit**: Implement a dedicated inside-medium pass (inverted normal, swapped IOR `1.33 / 1.0`, Snell's window + Total Internal Reflection outside the critical cone, 3-channel RGB Beer-Lambert + exponential fog; avoid 8-band spectral underwater paths whose cost exceeds 16 ms on mid-range dGPUs per [MDPI 2026](https://www.mdpi.com/2313-433x/12/12/660)).
- **Validation**: Capture `sandbox/water_styles_tour.txt` and `local_water_tour.txt` across all 6 `WaterPalette` presets plus a first-person underwater-to-surface camera crossing; verify fixed-route refraction and FFT cost on Intel UHD 620.
- **Rollback**: Fall back per tier to premultiplied alpha blend (Toaster/OpenGL/WebGL2), single-cascade/Gerstner waves, and map-fog underwater fallback via engine renderer tier flags.

### f.5 Section 1: POM Grazing-Angle and Distance Guardrails
- **Ownership**: `wiel-engine` (PHOTOREAL POM shader).
- **Design**: Scale POM step count by `dot(N, V)` (8-24 layers max), fade POM height amplitude smoothly to zero at grazing angles (`view_dir.z -> 0`) and mid/far RTS distances, and reuse the resolved parallax UV for every aligned material sample (`mat_albedo_rough` + `mat_normal_height`) so cracks never detach from shading ([LearnOpenGL Parallax Mapping](https://learnopengl.com/Advanced-Lighting/Parallax-Mapping); [CraftPBR 2026](https://craftpbr.com/guides/parallax-occlusion-mapping)).
- **Validation**: Inspect grazing-angle closeups in `texlab_pom_closeup.png` (`sandbox/texture_lab_tour.txt`) and measure PHOTOREAL frame time on Intel UHD 620.
- **Rollback**: Clamp `pom_scale = 0.0` (standard normal mapping) via graphics tier preset.
