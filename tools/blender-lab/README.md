# blender-lab: models written as Python, for Blender without a window

Each script builds one model from nothing, bakes its color and its occlusion, and writes the file that the game embeds. No model is downloaded: photographs are only looked at. The result is seen in `MODEL LAB` (`wiel_rts.exe modellab`).

| Script | Writes | Triangles |
|---|---|---|
| `ak47.py` | `assets/models/lab/ak47.glb` | 19,120 |
| `police_car.py` | `assets/models/lab/police_car.glb`: body, wheel, and the red and the blue of the light bar | 33,659 |
| `human.py` | `assets/models/lab/human.glb` (`bust.py`: only its head, for quick work on the face) | 53,610 |
| `golem.py` | `assets/models/lab/golem.glb`: 15 stiff parts | 46,564 |
| `marine_desert.py` | `assets/characters/marine_desert.chr` and `.tex`: skinned, 3 levels of detail | 29,802 |

`lab.py` has the tools for hard shapes and the writer of `.glb`; `clay.py`, distance fields; `figure.py`, the anatomy; `bake.py`, the unwrapping, the textures, the weights and the writer of `.chr`.

## Use
```sh
sh tools/blender-lab/run.sh golem some/folder --cols 3        # builds it and draws it
blender -b --factory-startup -P tools/blender-lab/golem.py -- assets/models/lab
blender -b --factory-startup -P tools/blender-lab/marine_desert.py -- assets/characters 2048
```
It needs Blender 5.3. The marine also needs `etcpak` in `target/pylibs`, installed with the Python of Blender (`python -m pip install --target target/pylibs etcpak`). A `.glb` takes under a minute and the marine about 100 s.

## Conventions
- Meters, +Y up, +Z front, left at +X. A part of the golem is written from its joint: the joints are in `J` of `golem.py` and again in `GOLEM_JOINTS` of `src/game/models/model_lab.rs`.
- The importer of the engine knows neither light nor varnish. What follows the dot in a material (`resin.glow`, `paint.gloss`, `plain.rubber`) travels as a part number over 100, and `models/model_lab.rs` turns it into the material.
- The marine uses the skeleton of `soldier.rs`, so every pose of the game fits it.

## Photographs looked at
None is in the repository, nor any part of them in a texture. All from Wikimedia Commons: `AK-47 type II noBG.png` (CC BY-SA 4.0), `Willimantic police car side view.gk.jpg` (CC BY-SA 4.0), `Ford Crown Vic P71 side front.jpg` and `Ford Crown Vic P71 front.jpg` (CC0), `Clay-golem.jpg` (CC BY 4.0) and `Doryphoros MAN Napoli Inv6011.jpg` (CC BY 2.5). The marine follows `assets/characters/marine` (Microsoft Rocketbox, MIT), drawn from nothing.
