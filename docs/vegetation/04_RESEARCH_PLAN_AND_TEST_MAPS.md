# Vegetation research plan and test maps

Capture the current renderer first. Start on legacy integrated graphics in TOASTER/LOW, then use the same design and camera paths to develop a visually rich HIGH/ULTRA reference. Proposed budgets are hypotheses to validate with unchanged gameplay and matched visual coverage. Browser support is a separate feasibility track.

## Phase 0 — Establish the baseline

Use the existing [foliage benchmark](../../sandbox/bench_foliage.txt) and [graphics console](../GRAPHICS.md) for native runs. Record the game and engine revisions, GPU and driver, CPU, memory configuration, OS/backend, graphics preset and actual internal render scale, resolution, caps, scene seed, camera routes, and active population.

| Profile | Baseline and initial goal |
| --- | --- |
| Legacy integrated, including Intel UHD 620 | TOASTER and LOW at 1280×720. Log current frame p50/p95/p99 first. For low, keep the whole-frame p95 within 5% of the measured baseline on the matched route. Track 33.3 ms p95 as a provisional 30 FPS target where the existing full scene can reach it. |
| Modern integrated, Iris Xe or Radeon 780M class | 1920×1080, 16.7 ms whole frame, provisional vegetation cap 4.5 ms |
| Mainstream dedicated, RTX 3060 or RX 6700 XT class | HIGH/ULTRA at 2560×1440, 8.33 ms whole frame and provisional 2.5 ms vegetation budget. Record achievable fidelity and pacing independently. |

Run at least three paired trials with alternating order on each device. For each measurement use the same seed, camera transform and simulation inputs. Separate cold load and warm steady motion. Warm up at least 120 frames, then sample a 30-second route. Record p50/p95/p99 of frame time and number and severity of hitches. If reporting 1% low FPS, state the calculation separately. Separate GPU timing from total frame pacing and annotate shared passes, uploads, and instrumentation cost.

## Six research phases

| Phase | A/B experiments | Initial decision gate |
| --- | --- | --- |
| 1. Micro geometry | Two crossed alpha-tested cards vs. opaque strips at equal projected coverage. Compare five vs. four segments, and jitter vs. clumps/rows. Begin with 100,000 candidate blades under a close, lateral, and tactical camera. | Test the original 30% raster savings hypothesis. Check whole-frame p95, coverage and shimmer. |
| 2. Tactical zoom | Compare thinning without widening and with width caps of 2.0× and 2.4×. Compare keeping micro geometry active at 90 m vs. fading 55–85 m into terrain color/normal detail. | Aim for micro passes within 1.35 ms on the modern iGPU and no distracting luminance step at the 25 m LOD crossover. |
| 3. Occlusion | Compare existing CPU/chunk visibility, frustum-only, and GPU Hi-Z including all setup costs. Try per-mip vs. single-pass reduction where supported and test conservative NPOT reductions and 0.25/0.45/0.70 m wind padding. Measure terrain-horizon culling separately if WebGL2 is pursued. | Mountain route aspiration at least 35% less work submitted and a pyramid within 0.20 ms. Include a flat no-occluder route. Reject visible false culls during storm or fast pan. |
| 4. Wind and interaction | Compare analytical sway vs. branch pivots and flutter. Test 256² vs. 512² at 50/200/500 stamps, then 30 Hz vs. 60 Hz update. | Initial modern iGPU target of 0.18 ms combined at 300 active units. Test 25 m/s boundary crossings, teleport reset, and legible tracks for at least 15 seconds. |
| 5. Jungle and shadows | Compare rectangular cards, trimmed hulls, and opaque leaves. Orbit flat billboards and 8×8/12×12 impostors at multiple sun angles. Compare full dynamic shadows with contact shadows plus cached or proxy middle/far cascades. | Investigate the proposed 2.5× understory overdraw and 45% shadow-pass saving. Check full-frame cost and visual continuity. |
| 6. Editor and RTS stress | Paint continuously on a 1024 m map, measure dirty uploads and undo memory, round-trip standalone and agent strokes. Compare dynamic budget scaling off and on with mixed units and effects. | Run at 400 active units, then 600 as stress. Record whole-frame tails and control response. Treat the 55 FPS 1% low and 150 ms browser load proposals as profile-specific stretch targets pending baselines. |

## Six test maps

Use fixed seeds and deterministic camera tours under the existing sandbox conventions. Dedicated map IDs, camera JSON files, and a vegetation benchmark selector are proposed interfaces. Start with scripted routes and choose permanent storage after checking the map format.

| Map ID | Size | Scene and camera routes |
| --- | --- | --- |
| test_01_wheat_grass_bezier | 256×256 m | Half meadow and half wheat with two row directions. Backlit 1.5 m view, 15 m mid view, 65 m tactical view, and rapid strafe. |
| test_02_hiz_mountain_occlusion | 512×512 m | Grass and wheat with 800 trees behind walls and hills. Ridge view, 360° turn and climb from valley. |
| test_03_wind_and_pivot_gallery | 128×128 m | Oak, pine, palm, banana, wheat and grass. Close branch attachment, field wave, and overhead view across calm, breeze, gusts, and storm. |
| test_04_interaction_clipmap_arena | 128×128 m | Wheat, tall grass, and ferns. 50/200/500 entities with a heavy vehicle column and repeated effects. Follow the column, move focus through 200 m of total travel to test wraps, and inspect tracks overhead. |
| test_05_jungle_overdraw_impostors | 512×512 m | Three vertical layers of dense jungle. Follow a ground route at 1.8 m, canopy view at 120 m, and full orbit through the impostor transition for a 2,000+ tree stress case. |
| test_06_rts_multibiome_stress | 1024×1024 m | Farmland, meadow, temperate forest, and river jungle around a base. Run a 60-second full tour, mixed-population gameplay near a biome border, and a zoom from 4 to 110 m. Include exclusions and vegetation state changes. |

## Additional experiments from the literature review

| Priority | Experiment | What determines the outcome |
| --- | --- | --- |
| First | TOASTER/LOW native A/B: current foliage, close opaque strips plus terrain-only distance, and trimmed alpha cards. Hold world placement and mean screen coverage constant. Test both open and occluded views at 720p, then change internal render scale. | Open terrain exposes raster and vertex cost. Ridge runs reveal whether culling saves enough to pay for itself. Keep the simpler configuration if savings fall within run-to-run noise. [AMD GPUOpen procedural grass](https://gpuopen.com/learn/mesh_shaders/mesh_shaders-procedural_grass_rendering/) · [Epic on aggregate geometry and overdraw](https://dev.epicgames.com/documentation/unreal-engine/working-with-naniteenabled-content) |
| First | Temporal coverage: compare normal alpha mips and coverage-preserving mips, then hard LOD with hysteresis, screen-door fade and supported temporal fade. Record silhouettes at static camera, slow orbit, lateral sprint, and tactical zoom. | Measure foreground mask coverage by distance plus frame-to-frame error against a reference capture of the same moving route. Inspect canopy thinning, transition flicker, ghosting and masked overdraw. Vary sun and background contrast. [Castaño on alpha coverage](https://www.ludicon.com/castano/blog/articles/computing-alpha-mipmaps/) |
| First | Shadow ladder: no plant shadow, cheap canopy proxy, static mid/far shadows, and full near wind shadows. A/B around trees with camera and sun movement. | Check added GPU work and visible shadow latency, proxy mismatch and swimming. Highlight per-preset costs on close and broad RTS views. [Epic on Fortnite vegetation shadow proxies](https://www.unrealengine.com/tech-blog/virtual-shadow-maps-in-fortnite-battle-royale-chapter-4?lang=en-US) |
| Next | Impostor ladder and shared memory: compare simplified mesh, single-frame impostor, and blended impostor with optional depth and normals. Try 8×8 and 12×12 capture grids. Stream compressed and fallback textures across repeated biome boundaries. | Report angular silhouette error, material changes under rotated light, peak resident bytes, transient staging, transcode time, bytes uploaded and route p99. One billboard can still be expensive when it fills the screen. [Epic Impostor Baker](https://dev.epicgames.com/documentation/unreal-engine/impostor-baker-plugin-in-unreal-engine) · [Khronos KTX 2.0 and Basis Universal](https://www.khronos.org/assets/uploads/apis/KTX-2.0-Launch-Overview-Apr21_.pdf#page=7) |
| Next | High-preset beauty isolation: same plant placements and fixed exposure with/without backlit transmission, terrain contact shading, wet leaf highlights, layered wind and proxy shadows. Add features one at a time, then test useful combinations. | Review motion clips of golden-hour wheat, dense jungle at eye level and an overhead canopy orbit. Record per-feature cost. Keep distant silvery shimmer, noisy highlights, repeated silhouettes and loss of unit readability visible in the review. |
| Next | Deformation and scaling robustness: toggle wind and field interaction while sweeping camera height and speed. Compare per-instance writes, reduced-frequency updates, and stable world-seeded thinning. | Test that a zoom or budget change never reseeds plants. Log p99, upload volume, cache churn and camera seam visibility. Verify gameplay results and vegetation exclusion masks across presets. |

## Profiling and regression review

Export frame-level CPU and GPU CSV/JSON where supported. Measure CPU chunk cull, stamps and uploads alongside depth prepass, Hi-Z, generation/cull, interaction, micro/macro rendering, impostors, and shadow GPU time. Count submitted and culled items by reason, rendered LODs, draw calls, residency by resource, and total frame pacing. If timestamp queries are unavailable, record pacing and available counters. Run overdraw and coverage diagnostic passes separately from timed benchmarks.

Use matched baseline and candidate captures for a fast orbit, lateral movement, zoom, backlit field, dense understory and high tactical view. Confirm gameplay determinism by comparing pathfinding/visibility/collision outcomes, saved paint data and macro placement across presets. Use fixed exposure/time of day for technical A/B, then demonstrate final grading separately.

Flag greater than 8% vegetation p95 regression on a matched route, inability to meet the legacy low-quality pacing gate, or candidate residency above 70 MiB integrated or 140 MiB dedicated. Investigate a mountain cull rate below 30% in context of its total frame benefit. Treat false occlusion, broken alpha and clipmap seams as visual regressions. Establish the machine-to-machine baseline and noise floor before making hard CI thresholds.
