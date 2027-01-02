# Water quality, seabed and underwater plan

> **Status**: proposal, nothing implemented. **Extends** [WATER_RENDERING.md](WATER_RENDERING.md) and [DEEP_SEA_AND_SUBMARINE_PLAN.md](DEEP_SEA_AND_SUBMARINE_PLAN.md).
> Those say what water and sea life to add. This one says how each graphics preset draws it, what it may cost and how it is accepted.

## Goal
1. Photorealistic water at `HIGH` and above, seen from over and under the surface.
2. A seabed with shape and life instead of a flat plane.
3. A measured, bounded cost on the weakest hardware.

## Where we start
From reading the code and documents on 2027-01-02. Nothing was run or measured for this plan.

- **Surface**: FFT waves, Jacobian foam, RGB caustics and refraction from `HIGH` up; optical palettes, shore foam, contact rings and a wake prototype. No planar reflections.
- **Seabed of the open seas**: `models/carrier.rs::seabed` is a flat plane of 24 x 24 quads at -17 m, colored by `seabed_color` in the engine. `DEVONIAN REEF` has its own.
- **Underwater**: colored fog (`lighting::water_fog`) and procedural caustics.
- **Low presets**: `TOASTER` also evaluates the caustics of `submerge()` on the seabed.
- **Cost**: no budget per preset and no refraction timings. `WATER LAB` runs at 26-27 FPS in `TOASTER` on an Intel UHD 620.

## What each preset draws

| Feature | TOASTER and CLASSIC | LOW, MEDIUM | HIGH | ULTRA | MAXIMUM |
|---|---|---|---|---|---|
| Waves | Analytic | Analytic | FFT, 3 cascades | FFT, 3 cascades | FFT, 3 cascades |
| Refraction | No | No | Yes | Yes | Yes |
| Reflection | Sky | Sky; SSR on MEDIUM | SSR 24 | SSR 40 and probes | SSR 64 and planar |
| Seabed relief | Yes | Yes | Yes, with POM | Yes, with POM | Yes, with POM |
| Rocks and plants | Sparse, near | Medium | Dense | Dense, farther | Densest |
| Caustics | One texture read | One channel | RGB | RGB | RGB |
| Surface from below | Flat color and rim | Fresnel window | Refracted | Refracted | Refracted |
| Sun shafts | No | No | 12 steps | 20 steps | 32 steps |
| Suspended particles | No | Few | Yes | Yes | Yes |
| Persistent foam, lens droplets | No | No | No | Droplets | Both |

Without the advanced renderer, `TOASTER` and `PHOTOREAL (CLASSIC)` keep looking the same (`AGENTS.md`).

## Budgets
GPU time of water, seabed and underwater together. **Proposals**, to be confirmed or changed by Phase 0.

| Preset | Hardware | Resolution | Budget |
|---|---|---|---|
| TOASTER | Intel UHD 620 | 1280x720 | 1.5 ms |
| LOW | Intel UHD 620 | 1280x720 | 2.5 ms |
| MEDIUM | Intel UHD 620 | 1280x720 | 3.5 ms |
| HIGH | Dedicated GPU, to be chosen | 1920x1080 | 3 ms |
| ULTRA | Dedicated GPU, to be chosen | 1920x1080 | 4.5 ms |
| MAXIMUM | Dedicated GPU, to be chosen | 1920x1080 | No limit of its own; the frame stays over 30 FPS |

## Seabed
- The **game** decides the shape: relief from a seed and the map, deeper far from coasts, with sand, rock and shelves. Gameplay and drawing ask the same height function, so the player, vehicles and bodies rest on what is seen. `World` clamps the open sea today: that has to change with it.
- Drawn by square tiles with distance LOD and skirts, built once. No per-frame heap allocations.
- Rocks, kelp, seagrass and coral are instanced, placed by depth and slope, with a reach per preset.
- The **engine** gets what another game could use: the seabed material, caustics that fade with depth and distance, sway of underwater plants. It names no map.
- Fish and other animals stay in the deep-sea plan and come after the seabed.

## Underwater
- The camera is classified with the same water body and wave height as gameplay, with a continuous waterline.
- Absorption by color follows the optical palette of the body; only the part of the view ray inside the water counts.
- The surface seen from below shows the sky inside the refraction window and reflects outside it.

## Phases
Each one is its own pull request, in the engine, the game or both.

1. **Phase 0, measure**: a sandbox tour with fixed cameras (shallow shore, open sea, over the side of the carrier, under water, looking up) in every preset, reference photos beside them, and timings taken by turns in one process.
2. **Phase 1, tiers**: settings for the table above, cheaper caustics at the low presets.
3. **Phase 2, seabed**: relief and materials first, then rocks and plants.
4. **Phase 3, underwater**: surface from below, absorption, shafts, particles.
5. **Phase 4, top presets**: planar reflections, persistent foam, lens droplets.

## Acceptance
A phase is done when:
- Before and after captures from the Phase 0 cameras are in the pull request, and the author accepts the look.
- Each preset is inside its budget, or the budget is changed with the reason written here.
- `TOASTER` does not lose frame rate against Phase 0 beyond the noise of the measurement.
- `OPEN SEA`, `OMAHA BEACH`, `FORTRESS ISLAND`, a map made in the editor with lakes and both labs pass their tours.
