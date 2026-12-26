# Graphics settings

`Esc` → `SETTINGS` → `GRAPHICS`. The page leaves half of the screen free to see each change, and holding `C` shows the classic PHOTOREAL to compare. Any change turns the preset into `CUSTOM`. The settings are saved in `graphics.txt`, next to the executable; scripts and `--console` neither read nor write it.

### Detailed tree leaves

DETAILED TREE LEAVES starts OFF in every preset. Choose 12, 20 or 32 meters for extra leaf clusters on nearby broadleaf jungle trees. Palms and distant trees retain their usual meshes. The console accepts `gfx set leaves 0|12|20|32`.

In `sandbox/bench_leaves.txt`, the iter build on Intel UHD 620 (Vulkan, headless, 1280x720, MEDIUM, frozen LOST VALLEY) averaged 8.01, 8.17, 8.39 and 8.59 ms of GPU time respectively. The scene submitted 137330, 156050, 193490 and 221570 triangles including shadows. Each distance ran twice in reverse order with three OFF samples in the same process. These preliminary timings exclude simulation and apply to this view only.

### Presets

| Preset | What it is |
|---|---|
| TOASTER | The fast mode, as always |
| PHOTOREAL (CLASSIC) | The detailed mode, as always |
| LOW | Light of the sky, haze, cloud shadows and new grading, with 60% of the pixels on each side and TAA |
| MEDIUM | 70%. Adds ambient occlusion and contact shadows |
| HIGH | 85%. Adds distant shadows, reflections, wet ground and relief |
| ULTRA | Every pixel. Adds soft shadows, light shafts and motion blur |
| MAXIMUM | Full quality at any distance and 4096 shadows. For powerful cards and captures |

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
- TAA and motion blur know how the camera moves, not each object: fast units are not blurred and may leave a slight trail.
- Reflections only show what is on the screen; the rest comes from the sky.
- The light of the advanced presets sees farther through the fog than the classic modes.
