# studio-models: models for the sculptor of Wiel 3D Studio

Each script writes a JSON file in `target/studio-models/`, and `wiel_studio sculpt` makes the model from it on the CPU alone: no Blender, no graphics card, no neural network. No model is downloaded except the head (below), and photographs are only looked at. The results are in `MODEL LAB` (`wiel_rts.exe modellab`), beside those of Blender.

| Script | Writes | Triangles |
|---|---|---|
| `taxi.py` | `assets/models/kits/studio_taxi.glb` and `.txt` | 44,600 in the body |
| `ambulance.py` | `assets/models/kits/studio_ambulance.glb` and `.txt` | its body has 63,000 vertices of the 65,535 that fit |
| `marine.py` | `assets/characters/studio_marine.chr` and `.tex` | 29,719 |
| `police.py` | `assets/characters/studio_police.chr` and `.tex` | 26,614 |

`props.py` makes what the map editor places: `python props.py SCULPTOR [NAME..]` writes and sculpts `assets/models/studio/*.glb`, bridges, a pier and fences, of 750 to 6,700 triangles. The origin of what crosses water is the level of the water, and the heights of its deck are written again in `src/game/models/studio_props.rs`, whose test compares them. `rocks.py` (broken by planes) and `street.py` (benches, signs, posts, rubbish) work the same way. Rock is the material `rock`: `stone` has the joints of a wall.

`studio.py` has the shapes, the drawings, the colors and what the vehicles share (doors, panes, seats, wheels); `person.py`, the skeleton, the head, the hands, the boots, the pouches and the cloth.

## Use
```sh
cargo build --profile iter -p wiel_studio
cd tools/studio-models && python taxi.py && cd ../..
target/iter/wiel_studio.exe sculpt target/studio-models/taxi.json --out some/folder --name studio_taxi
```
It needs Python with `numpy`. A vehicle takes 40 to 110 s the first time and a person 15 to 40 s. The parts that did not change come from `target/studio-models/cache`, so the next runs take seconds. `--size 1024` draws a person with smaller textures, for quick work. `tools/vgpu-lab` draws a `.glb` (`view.mjs`) or a `.chr` (`character.mjs`) to look at it.

## Conventions
- Meters, +Y up, +Z front, left at +X. The format of the JSON is in `wiel_studio docs cat sculpt`; the lines of the `.txt`, in [tools/blender-lab](../blender-lab/README.md).
- A wall thinner than two cells breaks when it is simplified: make it solid where nobody sees its inside.
- The material `resin` of the engine has veins: cushions and plastic use `plain`.
- The people use the skeleton of `soldier.rs`, so every pose of the game fits them. The engine takes 29,800 triangles per person.

## Where things come from
The heads start from the Human Base Meshes of Blender Studio (CC0), in `tools/blender-lab/anatomy`. The photographs looked at are among those that the README of `tools/blender-lab` lists. The badge, the patch and the name of the police officer are inventions.
