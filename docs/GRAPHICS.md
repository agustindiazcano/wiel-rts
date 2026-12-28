# Graphics settings

`Esc` → `SETTINGS` → `GRAPHICS`. The page leaves half of the screen free to see each change, shows live per-pass GPU timings (`SHD / AO / MAIN / VOL / POST`) and the active automatic RAM cache budget, and holding `C` shows the classic PHOTOREAL to compare. Any change (except `RAM CACHE`) turns the preset into `CUSTOM`. Switching to `OVERDRIVE` or supersampling (`> 100%`) shows a 10-second confirmation timer and never writes to `graphics.txt` until confirmed. The settings are saved in `graphics.txt`, next to the executable; scripts and `--console` neither read nor write it.

### Detailed tree leaves

DETAILED TREE LEAVES starts OFF in every preset. Choose 12, 20 or 32 meters for extra leaf clusters on nearby broadleaf jungle trees. Palms and distant trees retain their usual meshes. The console accepts `gfx set leaves 0|12|20|32`.

In `sandbox/bench_leaves.txt`, the iter build on Intel UHD 620 (Vulkan, headless, 1280x720, MEDIUM, frozen LOST VALLEY) averaged 8.01, 8.17, 8.39 and 8.59 ms of GPU time respectively. The scene submitted 137330, 156050, 193490 and 221570 triangles including shadows. Each distance ran twice in reverse order with three OFF samples in the same process. These preliminary timings exclude simulation and apply to this view only.

### Presets

| Preset | What it is |
|---|---|
| TOASTER | Classic fast mode for very slow PCs (still uses maximum safe RAM caching) |
| PHOTOREAL (CLASSIC) | Classic crisp PHOTOREAL without the advanced post-processing pipeline |
| ULTRA (CLASSIC) | Original `v0.1.8` ULTRA preserved as a fast, crisp default alternative (100% scale, horizon AO, 2D clouds, 2048 PCSS shadows, 24-step SSR, 12-step shafts, ACES, no heavy GI/3D clouds) |
| LOW | 100% native resolution SOTA look (downscaling is manual via `RENDER SCALE`): physical Rayleigh/Mie sky, aerial perspective, ACES (configurable to AgX/Neutral), film halation, hex-tiling, specular AA, multi-scatter GGX, micro-shadowing, per-object velocity vectors for TAA, and 16×16 tiled SRS local lighting |
| MEDIUM | 100% native resolution balanced tier. Adds SSILVB 32-bit visibility bitmask AO, Skylighting, analytical capsule shadows, contact & distant shadows, SSR, parallax, STBN-jittered light shafts + volumetric flashlight beam, LTC rectangular/tube area lights, grass actor collision, RAM-cached octahedral impostors, projected combat decals, depth-colliding GPU particles, and close-range WGSL Shader Twins (`< 8 m`) |
| HIGH | Upgraded former Ultra at 100% scale: SSILVB 1-bounce SSGI + compute spatial-hash / SDF World GI (no RT cores) with SIGMA/SVGF denoising, Rough SSR (5-mip history + virtual reflection motion vectors), staggered local env probes, 3-cascade JONSWAP/TMA FFT ocean with Jacobian/shoreline foam and RGB caustics, POM self-shadowing, translucent smoke shadows, Nubis3 3D volumetric clouds, 2048 PCSS+STBN soft shadows, 80×45×32 froxel volumetric fog & spotlights, 6-way volumetric smoke, heat haze & shockwaves, wet ripples & unit sheen, 24-step SSR, 12-step shafts, per-object motion blur |
| ULTRA | Next-gen AAA: 4096 shadows, High SSILVB + World SDF GI, Rough SSR + local env probes, 3-cascade FFT ocean + RGB caustics, High Nubis3 3D volumetric clouds, 160×90×64 froxel volumetric fog & spotlights (6-neighbor variance clipping), 24-tap AO, 40-step SSR, 20-step shafts, 16x anisotropy, long detail & foliage distances |
| OVERDRIVE | PC Destroyer: 150% supersampling (up to 200%), 32-tap AO, 64-step SSR, 32-step shafts, 160×90×64 froxel volumetrics, full Phase 3B world GI / FFT ocean / VFX stack, detailed tree leaves (32 m), uncapped distances (10 s revert protection) |

## Cost
Intel UHD 620, 1920x1009, `sandbox/bench_graphics.txt`, milliseconds of a frame (2026-12-25). The clock of this GPU varies: compare within a column.

| Preset | EARTH, close | RED MESA, base | RED MESA, from 60 m up |
|---|---|---|---|
| TOASTER | 7.0 | 6.9 | 6.4 |
| PHOTOREAL (CLASSIC) | 15.2 | 11.8 | 10.5 |
| LOW | 14.6 | 14.0 | 12.9 |
| MEDIUM | 20.3 | 18.1 | 17.5 |
| HIGH | 28.6 | 25.4 | 24.8 |
| ULTRA | 43.1 | 36.6 | 40.2 |
| MAXIMUM | 53.5 | 47.4 | 51.0 |

No other GPU has been measured. ULTRA with `HOLD FRAME RATE` at 30 settled at 1486x782 and 27.5 ms.

## Distance
- `FULL QUALITY DISTANCE`: beyond it, and from the command view, a lighter shader draws everything. Zoom counts as being closer.
- `DRAW DISTANCE`: how far small things are drawn. Hostiles follow their own rules and are always drawn.
- `MODEL DETAIL` and `GRASS DISTANCE`: triangles and plants in the distance.

## Console
`gfx toaster|photoreal|low|medium|high|ultra|maximum`, `gfx set NAME VALUE`, `gfx info` (names and values) and `menu graphics`. `python sandbox/graphics_shots.py OUT_DIR all photoreal ultra > script.txt` writes a script that captures the same places with several presets.

## Limits
- Rough SSR falls back smoothly to staggered local environment probes (`probes`) and sky IBL when off-screen, while World GI (`worldgi`) fills off-screen indirect bounce outdoors without leaking into dark underground interiors (`HOLLOW STATION`, `THE VAULT`).
- The light of the advanced presets sees farther through the fog than the classic modes.
- Hi-Z GPU occlusion culling (`GPU CULLING (HI-Z)` / `gpucull on`) defaults to OFF because it is neutral in open streets on iGPUs, though it cuts GPU time by 23%–37% in dense `BIG CITY` street views.
- `SNOW AND ICE` (`gfx set snow 0|1`, on from `LOW` up): relief, glints and light inside the snow, cracks and bubbles inside the ice and snow on the rocks of `ANTARCTICA`. GPU time on the UHD 620, 1280x720, `iter`, by turns, off / on: `LOW`, 11.9 and 13.0 / 13.3 and 13.5 ms on the dunes, 13.1 and 13.1 / 14.4 and 14.4 on the lake; `HIGH`, 36.6 and 41.5 / 30.3 and 30.0 on the dunes, 46.6 and 41.6 / 41.7 and 40.2 on the lake.
- `SIMULATED EXPLOSIONS` (`gfx set smokesheets 0|1`, on from `LOW` up): explosions and fires come from a gas simulation made beforehand (`tools/smoke-lab`), lit by the sun, instead of soft puffs. On the UHD 620 in `LOW`, with four explosions close to the camera in `GRAPHICS LAB`, by turns: 93.5 and 80.9 ms per frame with puffs, 74.9 and 61.2 with the simulation. Fuel leaves black smoke, a grenade or a shell gray smoke, and in loose ground it throws up earth, sand or snow; the sheet of the four, seen from the side and from above, takes 35.1 MB.
- Phase 3B controls are individually toggleable in `Esc` → `SETTINGS` → `GRAPHICS` and via console (`worldgi`, `roughssr`, `probes`, `fftocean`, `pomshadow`, `smokeshadow`, `grasscoll`, `impostors`, `decals`, `gpuparticles`). `TOASTER`, `PHOTOREAL (CLASSIC)`, and `ULTRA (CLASSIC)` keep every Phase 3B pass off for strict classic parity.

## Roadmap
See [docs/GRAPHICS_ROADMAP.md](GRAPHICS_ROADMAP.md) for the planned 6-preset SOTA graphics overhaul (`TOASTER` through `OVERDRIVE`), Minecraft/Skyrim/2023–2026 research synthesis, and Automatic Max-Safe RAM caching architecture.
