# smoke-lab: explosions and fires simulated beforehand

`smoke.py` simulates a gas, looks at it from the side and writes `assets/smoke/sheet.wsm`: 32 frames of each of `KINDS`: `blast` (fuel, 6 s), `fire` (repeats every 3.2 s), `shell` (a charge on hard ground, 5 s) and `dirt` (a charge in loose ground, 5 s). Explosions have most of their frames at the start. Each one is also seen from 60 degrees over the ground (`HIGH`), in 16 frames more, for the command view. The engine plays them with `smoke.rs` and `smoke.wgsl`; the game decides where in `src/game/ordnance.rs`. Nothing is downloaded: all of them come from the equations.

```sh
python tools/smoke-lab/smoke.py simulate blast FOLDER 64     # a draft, about 30 s
python tools/smoke-lab/smoke.py simulate fire FOLDER 40       # and shell, dirt: `pack` needs the four
python tools/smoke-lab/smoke.py preview FOLDER               # a picture of each, under a sun
python tools/smoke-lab/smoke.py pack FOLDER assets/smoke
```

It needs Python with `numpy`, `scipy` and `pillow`, and `gcc` for `gas.c`, which has the loops that touch every cell. The sheet of the game was made with `blast 100`, `shell 96`, `dirt 96` and `fire 72`: about 5 minutes for all, three at once with `OMP_NUM_THREADS=2`, on an i5-8365U. `SEED=n` changes the shape of the explosion. Drafts and finals share their noise, so a draft says how the final will look.

| Picture | Channels |
|---|---|
| Light (2048 x 6144, BC7) | Light that arrives from the right, the left and above; opacity |
| Heat (2048 x 6144, BC7) | Light from below, from the eye and from behind; heat |
| Motion (512 x 1536, two bytes) | How far the gas goes until the next frame |

`sandbox/smoke_sheets_tour.txt` captures them against the soft puffs, `sandbox/smoke_kinds_tour.txt` captures each kind, and `sandbox/bench_smoke_sheets.txt` measures both in turns. TOASTER and PHOTOREAL without the advanced renderer keep the soft puffs.
