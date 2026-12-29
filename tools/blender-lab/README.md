# blender-lab: models written as Python, for Blender without a window

Each script builds one model from nothing, bakes its color and its occlusion, and writes the file that the game embeds. No model is downloaded: photographs are only looked at. The result is seen in `MODEL LAB` (`wiel_rts.exe modellab`).

| Script | Writes | Triangles |
|---|---|---|
| `arsenal.py` | `assets/models/arsenal/Arm*.glb`: the 26 weapons of the game. With a name after the folder, only that one | 3,000 to 20,000 each |
| `ak47.py` | `assets/models/lab/ak47.glb` | 19,120 |
| `police_car.py` | `assets/models/lab/police_car.glb`: body, wheel, and the red and the blue of the light bar | 33,659 |
| `human.py` | `assets/models/lab/human.glb` (`bust.py`: only its head, for quick work on the face) | 53,610 |
| `golem.py` | `assets/models/lab/golem.glb`: 15 stiff parts | 46,564 |
| `marine_desert.py` | `assets/characters/marine_desert.chr` and `.tex`: skinned, 3 levels of detail | 29,800 |
| `policewoman.py` | `assets/characters/policewoman.chr` and `.tex` | 25,334 |
| `marines.py` | `assets/characters/squad_{man,woman}_{light,medium,heavy}.chr` and `.tex`: the new marines, one per run (`-- assets/characters woman heavy`). Seed of the face, skin, hair and eyes are rows of `PEOPLE` | 23,070 to 29,800 |
| `taxi.py`, `ambulance.py`, `firetruck.py`, `house.py` | `assets/models/kits/*.glb` and `.txt`: things with doors, panes of glass and an inside | 36,000 / 40,000 / 61,000 / 156,000 |

`coach.py` has what the police car and the taxi share; `kit.py`, doors, windows, wheels, solid boxes and floors.

`gun.py` draws a firearm in the pixels of its photograph and turns it into meters; `lab.py` has the tools for hard shapes and the writer of `.glb`; `clay.py`, distance fields; `figure.py`, the anatomy; `bake.py`, the unwrapping, the textures, the weights and the writer of `.chr`.

## Use
```sh
sh tools/blender-lab/run.sh golem some/folder --cols 3        # builds it and draws it
blender -b --factory-startup -P tools/blender-lab/golem.py -- assets/models/lab
blender -b --factory-startup -P tools/blender-lab/marine_desert.py -- assets/characters 2048
```
It needs Blender 5.3 (`marines.py` was run with 5.0). The marine also needs `etcpak` in `target/pylibs`, installed with the Python of Blender (`python -m pip install --target target/pylibs etcpak`). A `.glb` takes under a minute and the marine about 100 s.

## Conventions
- Meters, +Y up, +Z front, left at +X. A part of the golem is written from its joint: the joints are in `J` of `golem.py` and again in `GOLEM_JOINTS` of `src/game/models/model_lab.rs`.
- The importer of the engine knows neither light nor varnish. What follows the dot in a material (`resin.glow`, `paint.gloss`, `plain.rubber`) travels as a part number over 100, and `models/model_lab.rs` turns it into the material.
- The marine uses the skeleton of `soldier.rs`, so every pose of the game fits it.

## Kits: what opens and breaks
A kit is a `.glb` with a node per part and a `.txt` that says how they go together. `src/game/models/kits.rs` reads both and `src/game/kits.rs` moves them. One line per thing:

| Line | What it is |
|---|---|
| `body NAME` | Another mesh of the body |
| `part NAME px py pz ax ay az DEGREES [MESH YAW]` | A door: its hinge, its axis and how far it opens |
| `pane NAME PART [MESH x y z YAW]` | A glass that goes with a part (`-`: with the body) |
| `piece MESH x y z YAW` | A mesh used several times |
| `wheel MESH x y z` | A wheel; those of the right side are turned |
| `solid PART x0 y0 z0 x1 y1 z1` | A box that stops people and bullets; that of a door, only while it is shut |
| `floor x0 z0 x1 z1 A B AXIS` | Where to walk, from height A to height B along `x` or `z` |
| `lamp r g b x y z RADIUS`, `flash NAME r g b x y z` | A light, and a lens that flashes in turns |

No node may have more than 65,535 vertices. `RAYS=6` bakes a quick draft; the house takes about five minutes at full quality.

## Photographs looked at
None is in the repository, nor any part of them in a texture. All from Wikimedia Commons: `AK-47 type II noBG.png` (CC BY-SA 4.0), `Willimantic police car side view.gk.jpg` (CC BY-SA 4.0), `Ford Crown Vic P71 side front.jpg` and `Ford Crown Vic P71 front.jpg` (CC0), `Clay-golem.jpg` (CC BY 4.0) and `Doryphoros MAN Napoli Inv6011.jpg` (CC BY 2.5). Weapons: Beretta 92FS (CC BY-SA 4.0), MP5 (CC BY-SA 3.0), M4A1 (public domain), M249 (public domain), Remington 870 (CC BY-SA 4.0), Armscor MGL (CC BY 4.0), Javelin (public domain), Colt Python (attribution), M24 (CC BY-SA 3.0), M134 (CC BY-SA 3.0), M2 flamethrower (public domain), M1911 (public domain), Thompson (CC BY-SA 3.0), M1 Garand (CC BY-SA 4.0), M1 carbine (public domain), BAR (public domain), bazooka (public domain), MG 42 (CC BY-SA 2.0), M1903 (public domain), Karabiner 98k (CC BY-SA 3.0), MP 40 (CC BY-SA 3.0) and Luger P08 (CC BY-SA 2.0 fr). The trench gun is from its known measures; the plasma rifle and the smart gun are inventions. Vehicles, house and people (Wikimedia Commons): `831Richland.jpg` (GFDL 1.2), `Craftsmanhouse.jpg` (CC BY 2.0), `Sittingroom-edit1.jpg` and `Julie_child_kitchen.jpg` (CC BY-SA 3.0), `Darien_EMS-Post_53.JPG` (public domain), `Taxicabs_of_New_York_City.jpg` (CC BY-SA 3.0), `Two_Female_NYPD` (CC BY 2.0), and side views of American LaFrance fire engines. Creatures: `Tyrannosaurus_Rex_Holotype.jpg` (CC BY-SA 3.0), `FMNH_SUE_Trex.jpg` (CC BY-SA 4.0), `Paraponera_clavata.jpg` (CC BY-SA 4.0), `Bullant_apr07.jpg` (GFDL 1.2) and `Mantis_(European).jpg` (CC BY-SA 4.0). The heads of the marine and of the police officer start from the Human Base Meshes of Blender Studio (CC0). The marine follows `assets/characters/marine` (Microsoft Rocketbox, MIT), drawn from nothing.
