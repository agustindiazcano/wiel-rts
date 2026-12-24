# CPU Assist

This local experiment uses the GPU for rendering. The CPU tests objects against opaque
building panels before submitting the main view. The game supplies the panels for BIG CITY
and its deserted variant. Other maps keep their usual rendering path.

## Build

Use the local `feat/cpu-assist` branches of both repositories. Place the engine in
`../engine-test` next to the game. From the game root, run

```sh
cargo build --release --features cpu-assist --config "patch.'https://github.com/agustindiazcano/wiel-engine'.wiel_engine.path='../engine-test'"
```

Keep the local Cargo.lock change out of commits. The default build continues to use
the published engine v0.1.3 and hides the experimental menu item.

## What the modes do

- **OFF** skips the visibility grid. Each launch starts here.
- **ON** rebuilds a 96 × 54 depth grid from the current camera before drawing the city.
  Each cell requires full coverage by a single opaque panel. An object is skipped only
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
nothing. Check moving cameras and live simulation before considering a wider rollout.
