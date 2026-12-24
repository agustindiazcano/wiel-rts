# CPU Assist

This experimental option uses the GPU for rendering. All maps and both labs support it.
BIG CITY and its deserted variant use hand-selected building panels. Other scenes use
large front-facing triangles from visible static objects at the detail level actually
drawn. Each triangle can hide later submissions. The engine skips water, wind-deformed
triangles and terrain chunks. Open views may have no useful occluders.

## Build

The standard build uses Wiel Engine v0.1.5 and includes the CPU ASSIST menu item.
From the game root, run

```sh
cargo build --locked --release
```

The setting starts at OFF. To omit the menu item and city panel registration entirely,
build with `--no-default-features`.

## What the modes do

- **OFF** skips the visibility grid. Each launch starts here.
- **ON** rebuilds a 96 × 54 depth grid from the current camera each frame.
  Each cell requires full coverage by a single opaque panel or triangle. An object is skipped only
  if its projected bounding sphere is behind every cell it touches. Shadows stay independent.
- **AUTO** samples 26 frames off and 26 on. It ignores the first five frames of each
  window, then keeps culling for the next 240 frames only if the median frame time fell
  by more than 3% and at least 11 sampled frames skipped objects. Otherwise it leaves
  culling off until the next trial. Opening the menu resets the comparison.

AUTO uses elapsed frame time. Camera motion, VSync, loading and changes in clock speed
can affect the comparison. For controlled measurements use OFF and ON.

## Reproduce

Run from the game root with an empty map override directory and an existing
`sandbox/out` directory.

```sh
target/release/wiel_rts.exe --mute --novsync --gpu-timing --size 1280x720 --maps sandbox/out/assist_maps --script sandbox/bench_cpu_assist.txt
```

The script freezes a scene and runs OFF, ON, ON, OFF in each graphics mode.
Compare frame time, main pass time, triangle count and instances within each view.
The console accepts `assist off|auto|on`. The `stats` command shows the requested mode,
the last rendered frame's active state and its occlusion count. Compare the matching
PNG files in `sandbox/out` before attributing a speedup to invisible work.

## Local results on 2026-12-24

Intel UHD 620, Vulkan, Windows GNU release build with self-contained linking.
Windowed, frozen simulation, four seconds per sample. Each row uses a different camera.

| View | FPS OFF | FPS ON | CPU render/submit ms OFF → ON | GPU main ms OFF → ON | Triangles OFF → ON | Instances OFF → ON |
|---|---|---|---|---|---|---|
| TOASTER | 136.8, 139.4 | 140.6, 138.9 | 1.71 → 2.15 | 6.51 → 6.40 | 352547 → 325989 | 1537 → 1254 |
| PHOTOREAL | 111.4, 110.7 | 108.4, 110.5 | 1.87 → 2.21 | 7.74 → 7.84 | 626047 → 625411 | 1420 → 1367 |

Draw calls stayed at 159 and 226 respectively. AUTO left assistance off after the
TOASTER trial. The small changes in FPS do not establish a consistent benefit.
Both windowed screenshot pairs matched byte for byte, as did both headless pairs
and twelve additional deserted city views. Nine of the twelve extra views culled
nothing.

## Maps with automatic occluders (engine v0.1.5)

Headless captures at 960 × 540 with the simulation frozen, OFF against ON, in both
graphics modes. All 144 pairs matched byte for byte.

| Views | Pairs | Instances skipped with ON |
|---|---:|---|
| Chase camera, 14 maps and both labs, two directions | 64 | 0 in 62 pairs, 2 in the other two |
| Street level, NEON SQUARE, eight views | 16 | 0 to 18 |
| Street level, TOWN, eight views | 16 | 0 to 5 |
| Street level, WALL STREET, LV-2 and FORTRESS ISLAND, eight views each | 48 | 0 |

These counts are too small to expect a speedup. Frame times were not measured on these maps.

## Moving camera and live simulation

Use the windowed command above with `--script sandbox/bench_assist_live.txt`. Each run
reloads BIG CITY, places the player at (32, 128), waits 90 frames and starts running
toward (−224, −96) with a low chase camera. The benchmark starts after another 18 frames.
For the straight route, omit the `cam orbit` commands and replace each destination with
`cross 32 -300`. Save the six CSV files before the next run overwrites them.

The simulation advances 16 ms per frame with traffic and pedestrians active. Each sample
lasts six wall-clock seconds. Compare the first 600 CSV rows per sample (9.6 seconds
of simulation), using 1000 divided by the mean of the `frame` column for FPS.
This keeps simulated duration comparable. Traffic, loading and clock speeds can still
vary. The fixed simulation step means these FPS measure throughput rather than real-time
playback speed.

### UHD 620 results with engine commit `bf09dd6`

Windows, Vulkan, 1280 × 720, release, VSync off. Each entry pools 600 frames in
OFF/ON/AUTO order and 600 in AUTO/ON/OFF order. Each cell gives FPS and p99 frame
time in milliseconds. Lower p99 means shorter slow frames.

| Route | Graphics | OFF | ON | AUTO |
|---|---|---:|---:|---:|
| Straight | TOASTER | 236.7 / 7.33 | 234.5 / 6.57 | 239.2 / 6.34 |
| Straight | PHOTOREAL | 146.1 / 9.59 | 148.2 / 9.19 | 148.1 / 9.06 |
| Turns | TOASTER | 206.6 / 7.91 | 199.0 / 8.11 | 208.0 / 7.43 |
| Turns | PHOTOREAL | 124.3 / 10.54 | 124.4 / 10.83 | 123.2 / 11.03 |

The engine projects each planar wall once per unique corner. A depth bound and a
center-cell probe reject visible candidates before the full test. In a separate
in-process comparison with the previous algorithm, all 6.4 million sphere decisions
matched. Median CPU time for 2,000 queries including grid setup fell from 129.7 to
87.7 µs with eight panels and from 277.6 to 256.3 µs with 160 panels.

The live results show no consistent FPS gain. Keep OFF as default. In a separate
visual check, the simulation paused every 48 steps for a pair of captures with OFF
and ON. All 16 pairs were byte-identical. Seven checkpoints skipped 15–162 instances
and nine skipped none. No capture pauses occurred during the timing runs.
