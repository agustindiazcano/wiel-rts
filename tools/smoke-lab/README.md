# smoke-lab: explosions and fires simulated beforehand

`smoke.py` simulates a gas, looks at it from the side and writes `assets/smoke/sheet.wsm`: 32 frames of an explosion (5 s, most of them at the start) and 32 of a fire that repeats every 3.2 s. The engine plays them with `smoke.rs` and `smoke.wgsl`; the game decides where in `src/game/ordnance.rs`. Nothing is downloaded: both come from the equations.

```sh
python tools/smoke-lab/smoke.py simulate blast FOLDER 64     # a draft, about 30 s
python tools/smoke-lab/smoke.py simulate fire FOLDER 40
python tools/smoke-lab/smoke.py preview FOLDER               # blast.png and fire.png, under a sun
python tools/smoke-lab/smoke.py pack FOLDER assets/smoke
```

It needs Python with `numpy`, `scipy` and `pillow`, and `gcc` for `gas.c`, which has the loops that touch every cell. The sheet of the game was made with `blast 108` and `fire 72`: about 5 minutes for both, with 5 threads of an i5-8365U. `SEED=n` changes the shape of the explosion. Drafts and finals share their noise, so a draft says how the final will look.

| Picture | Channels |
|---|---|
| Light (2048, BC7) | Light that arrives from the right, the left and above; opacity |
| Heat (2048, BC7) | Light from below, from the eye and from behind; heat |
| Motion (512, two bytes) | How far the gas goes until the next frame |

`sandbox/smoke_sheets_tour.txt` captures them against the soft puffs, and `sandbox/bench_smoke_sheets.txt` measures both in turns. TOASTER and PHOTOREAL without the advanced renderer keep the soft puffs.
