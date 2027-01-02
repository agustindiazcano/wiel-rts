# An agent on the map that is being edited

The author keeps the game open in the editor and talks to an agent. What the agent places, digs, paints or lights up shows at once, without building nor opening the map again.

For an elevated lake on a custom map, sculpt its banks and use `make water place X Z Y RADIUS` in the editor. The surface uses absolute elevation `Y`, and the radius is in meters. `make set global_water off` disables the sea at zero meters. `make set water_color glacial` selects the color for the next body. Use `make water info` to list the bodies and `make water at X Y Z` to check the depth at a point. Save with `editor save`.

## How to connect
1. Build both programs: `cargo build --profile iter` and `cargo build --profile iter -p wiel_studio`.
2. Open the game and a map in the editor (`Esc` → `MY MAPS`). The link opens with the editor; `--no-link` keeps it closed.
3. In Claude Code, `.mcp.json` already starts `wiel_studio mcp` from this folder. Any other MCP client can run the same command.

The game listens only on `127.0.0.1`, on a port and with a key that change every time. They are in `agent_link.json`, in `%LOCALAPPDATA%\WielRTS` (`WIEL_LINK_DIR` changes the folder). Pictures are left there too, eight at most for each game.

## Making a whole map while the author watches
The game takes commands from its standard input, so an agent with a terminal needs nothing else. This opens the window and leaves it waiting for the lines that are added to a file (Git Bash, from the root):
```sh
: > live.txt
tail -n +1 -f live.txt | target/iter/wiel_rts.exe --console > live.log 2>&1   # in the background
```
Then add lines to `live.txt`, a few seconds apart, and read the answers in `live.log`:
```text
gfx medium
make new 1 medium flat grass 7
make name VILLAGE
agent follow on
agent show 0 0 90 A VILLAGE WITH EIGHT BUILDINGS
agent apply sandbox/agent/village.json
make set enemy_waves soldiers
make set first_wave 40
make set extra_wave 15
editor save
editor press START
```
- `make new N` replaces map `N`: use a free number (`maps/custom<N>` next to the executable).
- To show the work, split the patch into steps (roads, buildings, cover, units, waves), each with its `agent show X Z ACROSS TEXT`. `village.json` is the whole of one.
- `editor on` goes back to the editor from the battle, as `FINISH` does. The rules of the waves are not in a patch: they go with `make set`.
- `enemy_waves` takes `off`, `infected`, `aliens`, `machines`, `dinosaurs`, `frozen`, `insects`, `soldiers`, `wehrmacht` or `own_mix`, whose mix starts with infected.
- Buildings with rooms, stairs and furniture: `house_cream`, `flats`, `market`, `hospital`, `cabin_1`, `lodge_1` and the rest of `buildings` in `map_list_assets`, which gives their size and floors. See "Buildings" below.
- Structures of the base that can be entered: `build_barracks` (15 x 10 m), `build_bunker`, `build_armory` and `build_infirmary` (9 x 7 m), as a `unit`. With `yaw_deg` 0 the door looks to +Z; only quarter turns. Seen from above, the roof opens where the player is.
- The squad escorts the player and leaves the buildings. To keep each one in its place, just after `START`: `cam command`, `select all`, `key h on`, `frames 2`, `key h off`.
- `tactics` says where each soldier is, and `screenshot FILE` what is on the screen.

## Tools
| Tool | What it does |
|---|---|
| `map_get` | Size, relief, settings, what the author placed and the layer of the agent |
| `map_list_assets` | Every name that a patch can use, and what is not there yet |
| `map_get_selection` | What "this" and "here" are: selection, last place of the mouse and center of the view |
| `map_validate_patch` | Errors of a patch, without applying it |
| `map_apply_patch` | Applies it as one step: `Ctrl+Z` undoes it whole |
| `map_make_model` | Sculpts a model for this map and adds it to the palette at once. See "Models of the map" |
| `map_undo_patch` | Undoes the last patch, only if the author did nothing after it |
| `map_capture` | Picture from the top (north up) or at an angle, from the camera of the agent |
| `map_show` | Flies the drone of the agent to a place, with a short text |
| `map_play_test` | `START` and `FINISH` |

## Who owns what
- The agent has a layer of its own, `maps/<map>/agent_layer.json`. What the author made is in other files, and nothing that an agent sends can name it: on a map made here they are `human_layer.json`, `heights.r16` and `paint.r8`, in the same folder, and on a map of the game, `maps/<map>.txt`. Never write in them.
- What the author placed has an id that does not change, `h12`, at the end of each entry of `objects_of_the_author` and `units_of_the_author`. It is only to talk about it.
- If the author moves, turns or changes something of the agent by hand, it is `locked` and the agent cannot touch it. If the author deletes it, it leaves the layer.
- `AI MAY CHANGE IT`, in the panel, gives the agent what is selected, also what the author placed. Pieces that came with a map of the game cannot be given.
- Changes of the ground remember what they moved, in `agent_ground.txt`. They can be taken back later and what the author sculpted before or after stays.
- An agent never saves: the author does, with `SAVE`.

## Seeing it work
The agent has a camera of its own. A drone with its name flies to what it works on and marks the edge of it, and `FOLLOW AI` shows what the drone sees until the author moves the view. Its pictures are drawn to another image (`Renderer::draw_apart` of the engine): the window keeps its view, but it waits for those frames.

## Brushes
| Entry | What it makes |
|---|---|
| `scatter` | Woods, rocks and ferns over a `polygon`, a `path` with `width` or a circle. `prefabs` (a name that comes twice is used twice as much), `spacing`, `clumps` from 0 to 1, `vary` for the sizes and `seed`. It goes around water, roads, slopes and what is there. 600 models at most |
| `line` | Fences, walls and barriers end to end along `path` |
| `curve: true` | Bends the points of a `path` or `polygon`: roads, rivers, lakes |
| `ragged` | Meters that the edge of a zone wanders. 1 to 3 for lakes and mud, 0.3 for a road |
| `rough` | Meters of bumps on `raise`, `lower` and `level` |

A `scatter` or a `line` is saved as one `prop` for each model, with its `group`. Sending the same `id` again replaces all of them, and removing it removes them all. `sandbox/agent/valley.json` uses every one, and `sandbox/agent_brushes_tour.txt` captures it.

## Buildings
Each one is an entry with `type` `unit` and the name of the building in `unit`:
```json
{ "id": "home", "type": "unit", "unit": "house_blue", "pos": [-22, 0, 17], "yaw_deg": 180 }
```
- With `yaw_deg` 0 the front looks to +Z. They turn by quarters and stand on whole meters.
- The ground gets level under each one, also on a hill, and what stands next to it goes up or down. The sculpted land is not touched: without the building it is as it was.
- Two that are closer than 3 to 4 m share the height of their ground. The answer of a patch warns about buildings over each other or past the edge.
- What is placed inside stands on the ground floor. For a model upstairs, `y` is 3.2 for each floor.
- In the editor `Page Down` takes the upper floors away to look inside, and `Page Up` brings them back.
- `sandbox/agent/hamlet.json` has eight of them, and `sandbox/buildings_tour.txt` captures it.

## Models of the map
Bridges and piers (`bridge_wood`, 14 m; `bridge_stone`, 18 m; `pier`, 12 m) go along their z: turn them with `yaw_deg` so that both ends lie on the land, which has to be about 1.5 m over the water. `scale` makes them longer. While the map is played, people, wheels and paths go over them (`models/decks.rs`) and nobody goes under. While it is edited there are no decks, so do not place units on them. Fences are pieces of 3 m for `line`; `gate_farm` takes 4 m.

When no prefab fits, the agent makes one: `map_make_model` takes a `name` and a `sculpt` (the `looks`, `parts`, `fields` and `curves` of `studio_docs_cat sculpt`), sculpts it on the CPU and hands it to the game. It answers with the `prefab`, `made_<name>`, which goes in a patch like any other, also in `scatter` and `line`.
- The author has it too, in `OBJECTS` → `MADE FOR THIS MAP`.
- The same `name` again replaces it, also where it was placed: that is how to correct it after a `map_capture`.
- `solid` is the box in meters that nobody walks through. If missing it is the whole model; `[0, 0, 0]` stops nobody.
- 24 models for each map and 30,000 triangles for each model. What is repeated many times should have 3,000 or less.
- They are saved with the map, in `maps/custom<N>/models/`: the `.glb`, the `.json` it was sculpted from and the list, `models.json`. Only the maps made in the editor have them.
- A model that was placed is not removed until the map is opened again, because `Ctrl+Z` could bring it back.
- In the console, `agent model FILE.glb NAME [X Y Z]` takes a file of `wiel_studio sculpt`. Code: `src/game/crafted.rs`. `sandbox/agent_models_tour.txt` captures it.

## The file
An agent without MCP can write `agent_layer.json` while the map is open. The game looks at it twice a second, takes all of it or nothing, and leaves the answer in `agent_report.json`.

```json
{ "version": 1, "entities": [
  { "id": "ice", "type": "terrain_op", "op": "surface", "surface": "ice", "polygon": [[-40, 10], [-12, 8], [-10, 34]] },
  { "id": "hill", "type": "terrain_op", "op": "raise", "pos": [20, 0, 20], "radius": 12, "height": 5, "feather": 8 },
  { "id": "bags", "type": "prop", "prefab": "bag_wall", "pos": [5, 0, 45], "yaw_deg": 0 },
  { "id": "guards", "type": "squad", "unit": "soldier", "count": 6, "pos": [5, 0, 48], "yaw_deg": 180 },
  { "id": "night", "type": "environment", "set": { "hour": 21, "rain": 0.6 } } ] }
```
- Meters; `y` is the height over the ground; `yaw_deg` 0 looks to +Z, and north is -Z.
- A squad is saved as one `unit` per head, with its `group`. Removing the name of the squad removes them all.
- Human units accept `"owner": "player"` or `"owner": "enemy"`. Omitting it keeps the unit's default side. For the current selection, the console command is `make player default|player|enemy`.
- Fields that do not exist are errors. The maps of the game only take `prop`.
- Shape in `src/game/mapfile/schema.rs`, rules in `validate.rs`.

## Without an agent
`agent apply|check FILE|model FILE.glb NAME [X Y Z]|undo|map|assets|selection|allow on|off|show X Z ACROSS TEXT|follow on|off|link` in the console. `sandbox/agent_layer_tour.txt` captures it. `python sandbox/agent_link_check.py target/iter` drives a real game through `wiel_studio mcp`, in under a minute.

## Roadmap: Lush-Inspired Tools & AI-First Blueprint-to-Map Generator
See [AI-First Map Editor & Blueprint-to-Map Generator Plan](AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md) for the planned non-destructive **Heightmap Stamps**, **Auto-Texture**, **Spline Roads/Bridges/Creeks** (with automatic traffic and AI splines), semantic **2D/3D Sketch-to-Real-Map** blueprint compiler (`blueprint.json`), and closed-loop `map_audit` tooling for both humans and AI agents.
