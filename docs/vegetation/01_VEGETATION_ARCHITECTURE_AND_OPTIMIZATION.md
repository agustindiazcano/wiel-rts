# Vegetation architecture and optimization

This proposal covers procedural grass and crops, persistent trees and understory, shared wind and interaction, and performance budgets. The [catalog](02_BIOME_ASSET_CATALOG.md), [editor](03_MULTI_BIOME_BRUSH_EDITOR.md), and [test plan](04_RESEARCH_PLAN_AND_TEST_MAPS.md) complete it. All budgets, asset limits, and distances are starting hypotheses.

## Rendering targets

An RTS camera can move from roughly 3 m above ground to 120 m. A wide view projects many individual blades below a pixel and wastes fragment work in 2×2 quads. Close views need deliberate silhouettes, coherent motion, and contact with the ground. The simulation may have hundreds of moving entities, so plant visuals must derive from shared inputs. Roads, buildable ground, and unit readability matter at every zoom. Visual density and draw distance must leave gameplay visibility, collision, and route decisions identical across presets.

| Layer | Near | Middle and far |
| --- | --- | --- |
| Micro vegetation | World-anchored opaque quadratic Bézier strips for grass, wheat, and weeds | Stable thinning, compensating width, and a transition to terrain coloration and crop rows |
| Macro vegetation | Trees, palms, shrubs, and large ferns in persistent instance lists, with baked branch pivots where useful | Mesh LODs and hemispherical octahedral impostors |
| Wind | Shared gust field, branch flex, and leaf flutter | Cheaper canopy sway and reduced variation in distant shadows and impostors |
| Interaction | Camera-ground-centered toroidal field, stamped by nearby entities | Smooth edge fade and separate gameplay state for persistent damage |

## Backend paths

Use the current native wgpu renderer as the first baseline. Compare its existing geometry, culling, and impostors against proposals before introducing a second pipeline. The source proposal describes native/WebGPU compute and a WebGL2/WASM fallback. Treat web deployment as a separate capability investigation. Verify actual targets and limits before making web parity a milestone.

| Stage | Native wgpu or verified WebGPU | WebGL2 feasibility path |
| --- | --- | --- |
| Micro geometry | Compute dispatch over world-anchored grid, bounded append or compacted instances, indirect draws | CPU frustum and distance culling of 32 m chunks, instanced draws, vertex texture sampling of height and biome data |
| Occlusion | Existing CPU hierarchy as a baseline, then optional compute Hi-Z with conservative bounds | CPU terrain horizon test at chunk scale, no synchronous GPU depth readback in the frame loop |
| Interaction | Compute stamps and spring integration | Verify renderable floating-point targets and blending capabilities before testing RGBA16F ping-pong |
| Wind | Analytical wind, scrolling texture, or compute field | Prebaked RG8 or RG16F noise with scrolling vertex samples |
| Macro submission | Instances grouped by species, LOD, and compatible mesh/material, indirect draws where supported | Chunk-visible instancing grouped by species and LOD |

Share deterministic placement, curve behavior, biome data, and visual acceptance shots. Equivalent output is a test objective. Gate optional formats, shader features, texture arrays, and indirect modes by device support. General renderer, import, and physics primitives belong in the engine. Biomes, authored assets, map state, and gameplay rules belong in the game.

## Micro vegetation

- Snap the camera-centered grid origin to integer multiples of cell size and derive each sample from a hash of its absolute world cell. Persist height, biome weights, crop direction, and exclusion state. Keep cell identity fixed when reducing density or the active radius so wind, motion, and LOD changes do not reseed the field.
- Try a 3×3 Voronoi neighborhood for clumps with correlated height, maturity, orientation, and lean. Begin with a clump scale of 0.35–0.60. In crop fields, compress jitter across the furrow direction and modulate density periodically so inter-row soil is visible.
- Generate triangle strips from vertex and instance indices. Proposed LOD0 uses five segments (11 vertices, nine triangles) or four on low settings (nine vertices, seven triangles). LOD1 uses two segments (five vertices, three triangles). Start with 25 m and 90 m split distances and tune using projected footprint.
- Taper grass to a tip. For wheat, keep stalks narrow through normalized height 0.55, widen at 0.60–0.88 for the head, then taper. Reeds and corn can use wider ribbons and stronger middle curvature. Raise or lower the displaced tip using the root-to-tip distance constraint. This bounds the chord length, so measure curved strip length if arc-length preservation matters.
- Compare edge-on screen-space widening with unmodified silhouettes. Try bent strip normals by adding a lateral component of roughly 0.45 toward each edge. Check glare and temporal shimmer while strafing.
- Reduce density deterministically toward a 12–18% retained fraction at the end of the blade range. Try width multipliers capped at 2.0× or 2.4× and evaluate measured screen coverage. Near 45 m of altitude, evaluate distance relative to the ground focus. Test a 55–85 m altitude fade into terrain color, rows, and detail normals.
- Candidate instance layout is two vec4 values, position/height and yaw/lean/width/type variation. At 32 bytes × 65,536 instances the buffer alone takes 2 MiB, excluding double buffering and indirect arguments.

## Macro vegetation

Use comparable silhouettes to benchmark rectangular alpha cards, contour hulls with six to eight vertices, and opaque modeled leaves. Wide tropical leaves can start at 12–28 triangles each. Measure the balance between vertex work and cutout overdraw on each GPU. Preserve projected canopy area across mesh LODs and test coverage-preserving alpha mips for the remaining cutouts.

Test occluder depth from terrain, large rocks, walls, and buildings. Build a conservative minimum depth pyramid for reverse-Z, including odd-sized mip edges. Cull only when the entire projected bound is covered. Account for near-plane intersections, wind envelopes, and camera motion. Start with 0.45 m of micro padding and 1.5–3 m for canopies. Run a reference with culling disabled to find missed visible geometry. Use front-to-back opaque submission and charge the prepass and pyramid against their measured whole-frame savings.

At 70–120 m, try hemispherical octahedral impostors with 8×8 or 12×12 views and optional object-space normals/depth for relighting and parallax. A quad uses two triangles, while blended samples and depth still cost GPU time. Compare single-view sampling against three-view blends. Evaluate an 8–12 m transition band and compare hard switching with hysteresis, 4×4 Bayer dither, and temporal options supported by each preset.

Future experiments may test meshlets with 64–128 triangles and a visibility buffer on eligible hardware. V1 can be evaluated with conventional draws and compute.

## Wind and interaction

1. Use two scrolling octaves of coherent 2D noise for field-scale gusts and trunk sway. Try analytical wind or a precomputed texture before allocating a compute update.
2. Bake branch pivots, bend axes, and stiffness for hierarchical branch flex around the trunk joint. Use leaf phase and local gust strength for subtle 5–9 Hz flutter. Cull high-frequency movement with projected size.
3. Use a 60×60 m toroidal camera-ground field with 256² (23 cm/texel) or 512² (12 cm/texel) resolution. Snap origin to texels and clear newly exposed strips. Clear the whole field on jumps larger than its span. Fade near edges. Keep persistent crop tracks or terrain damage in map/world data when required.
4. Prototype bounded 16-byte stamps with XZ position, packed XZ velocity, packed radius, and strength. Start with caps of 512 and 1,024 stamps (8 and 16 KiB per update). Source stamps through game-side spatial queries and existing physics positions. Try 0.45 m infantry stamps, two tracks or an oriented footprint for heavy vehicles, and 0.25 s radial pulses.
5. A two-axis spring needs two signed deflection components and two signed velocity components. Add a separate trample channel, or benchmark a simpler one-field decay. Use a bounded fixed timestep and document wrap behavior. Body colliders are candidates for trunks only. A toppled tree can fall for about 1.5 s before becoming a stable obstacle or clearing according to map rules.

Candidate recovery parameters:

| Material | Spring stiffness | Damping | Trample recovery per second |
| --- | ---: | ---: | ---: |
| Short grass | 14 | 5.5 | 0.18 |
| Ripe wheat | 8 | 4.5 | 0.04 |
| Ferns and understory | 22 | 3.8 | 0.45 |
| Brittle crops | 6 | 6 | 0.01 |

## Shading and shadows

Use a vertical AO ramp for blades (starting at 0.28 with exponent 0.75), baked canopy AO for trees, and terrain color/normal blending near the lowest 20% of blades. Compare a cheap view-dependent transmission tint against richer leaf transmission on sunlit and backlit shots. Tropical leaf roughness of 0.25–0.38 is a candidate under wet lighting. Verify highlights in motion.

Near silhouettes can use dynamic cascade shadows and optional short contact rays (four to six steps). Try frozen or slower wind in middle/far shadow passes, coarse silhouette proxies, and cached cascades. A cache must account for camera movement, light movement, and geometry changes. Compare update intervals of 2–4 and 8–16 frames with invalidation-driven updates. Keep distant shading convincing even when detailed shadows are disabled.

## Initial budgets

The original aspirational targets are 4.5 ms of vegetation inside a 16.7 ms frame on a modern iGPU at 1080p and 2.5 ms inside an 8.33 ms frame on a mainstream dedicated GPU at 1440p. The legacy iGPU gate in the [test plan](04_RESEARCH_PLAN_AND_TEST_MAPS.md) takes priority for low presets. Account for shared stages once and any padding explicitly.

| Stage | Modern iGPU draft (ms) | Dedicated GPU draft (ms) |
| --- | ---: | ---: |
| Occluder prepass | 0.60 | 0.25 |
| Depth pyramid | 0.20 | 0.12 |
| Generation and culling | 0.45 | 0.22 |
| Interaction and wind | 0.18 | 0.08 |
| Micro geometry | 1.35 | 0.75 |
| Macro geometry | 1.10 | 0.65 |
| Impostors | 0.25 | 0.15 |
| Amortized shadows | 0.37 | 0.28 |
| Sum before any headroom | 4.50 | 2.50 |

Draft memory by stage is 2/4 MiB of micro instances, 4/8 MiB of macro instances, 1.5/5 MiB of wind and interaction, 32/64 MiB of macro atlases, 16/32 MiB of impostors, and 8/16 MiB of maps for integrated/dedicated profiles. Keep actual resident totals for GPU resources, shared system memory, upload staging, decompression, and mip chains. Evaluate KTX2/Basis transcode formats, packed attributes (20–24 byte vertex stride candidate), and batching by compatible assets. Texture arrays simplify bindings but do not combine dissimilar index ranges automatically.

Keep the first low preset fixed while benchmarking. Later, test adaptive density and LOD with hysteresis and deterministic thinning. Trial inputs include a 30-frame average, a 1.5 ms excess threshold, an earlier LOD split, reduced contact shadow resolution, and earlier impostors. Measure oscillation and transition cost before enabling automatic changes.
