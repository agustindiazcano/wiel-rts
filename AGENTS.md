# AGENTS.md — Wiel RTS (the GAME)

> **This repository is the game, not the engine.** The engine is [Wiel Engine](https://github.com/agustindiazcano/wiel-engine) and comes in as a dependency, pinned to a tag in `Cargo.toml`. "Wiel RTS" is a code name: the game does not have a final name yet.

| | Game: `wiel-rts` (here) | Engine: `wiel-engine` |
|---|---|---|
| What it is | Executable `wiel_rts` | Rust library `wiel_engine` |
| What goes in it | Maps, models, enemies, weapons, vehicles, cinematics, menus, sounds, sandbox | Rendering, shaders, lights, shadows, LOD, mesh builder, glTF importer, camera, input, audio, particles |
| Rule | Does not copy engine code: request the change there | Cannot name maps, units or rules of this game |

**How to decide where a change goes**: if it would be useful to a different game, it goes in the engine. If not, it goes here.

## Language: Everything in English
Everything written in this repository is in English, whatever language the conversation with the author is in:
- Text shown by the game: HUD, menus, shop, captions, signs on the maps, names of units and vehicles.
- Code, identifiers, comments, tests, console messages and sandbox scripts.
- Documentation (`README.md`, `AGENTS.md`, `CONTROLS.md`, `PENDING.md`, `LASTCONTEXT.md` and any other), file names, branches, commits and pull requests.

If you find text in another language, translate it. Proper names are kept.

### Working with a local engine
To try engine changes without publishing them, clone both repos and build like this (the change is not saved in any file):
```sh
cargo build --profile iter --config "patch.'https://github.com/agustindiazcano/wiel-engine'.wiel_engine.path='../engine-test'"
```
The path is the folder where the engine is cloned; on the author's PC it is `../engine-test`. This can modify `Cargo.lock`: do not commit it like that. When the change is ready, it is pushed to the engine with a new tag and `tag` is updated here in `Cargo.toml`.

## Building and Running: the Agent Does It, Without Asking
Building, testing and opening the game are basic steps of any task. **Do them yourself, always, in the same turn**: do not ask for permission, do not hand commands to the author and do not leave "now build it" as a next step.

1. **After pulling, changing branch or touching code**: run `cargo check --all-targets` locally; **always run the full test suite in parallel on GitHub Actions (CI)** instead of spending local time on broad test runs (locally, run only narrow tests for what changed when needed, or let GitHub CI run them in parallel on the PR). Build with `cargo build --profile iter` when checking in-game or opening the executable.
2. **Check it in the game**: `target/iter/wiel_rts.exe --headless --script X --exit-after-script --maps EMPTY_FOLDER`, and look at the captures and the `[console]` answers.
3. **When the author wants to play or see it**: build first, then open `target/iter/wiel_rts.exe` with its window, on the map in question (`wiel_rts.exe bigcity`).
4. **If a tool is missing**: look for it, install it if it is not there, and go on. Only ask when it needs administrator rights, money or a password.
5. **At the end**: say in a line or two what was built, whether it passed and where the executable is.

The tools: [Rust](https://www.rust-lang.org/) and a C compiler for the kernels of `csrc/` (`build.rs` calls it). On the author's PC everything is installed: plain `cargo` is in PATH, with the MSVC toolchain and Visual Studio Build Tools 2022. The GNU toolchain in `target/toolchain` is an older one: do not mix them, since each change of toolchain rebuilds everything.
- A full build takes 2 to 5 minutes (after a big pull, a new engine tag or a change of toolchain): run it in the background. The next ones are much shorter.
- If the build cannot replace `wiel_rts.exe`, the game is open: ask the author to close it, do not kill it.
- **Never run `cargo clean` nor delete `target/`**: the saved maps are in there.

This is not a permission for everything: publishing, merging, and deleting work or saved maps are still the author's decision.

## Maps and Scenes: the Agent Makes Them, With the Author Watching
The game has a map editor with controls of its own for an AI: a layer, a drone that shows where it works, brushes, undo and pictures. **You can open the editor and make a whole map yourself**: ground, roads, buildings, units, waves, weather, and try it. How: [docs/MAP_AGENT.md](docs/MAP_AGENT.md).

1. **Choose the way.** If the author says "editor", or that they want to watch, open it at once and do not ask. If the request does not say how, ask once, with these options:
   - **The editor, live** (the usual one): a map to play or to try something. The author sees each change in the window.
   - **A map in code** (`src/game/world/`): when it needs rules, missions or buildings that the editor does not have.
   - **A scene in code**, for a video or a cinematic: see below.
2. **Read the request for who fights.** "Enemies with weapons" or "soldiers" is `make set enemy_waves soldiers`; `own_mix` starts with infected. If it is not clear who comes, ask in the same question.
3. **Work in the window, by steps**, with `agent show` before each one, and not in a hidden game that is shown at the end. Try the steps first with `--headless` and `--maps` in an empty folder.
4. **Never replace a map of the author**: look in `maps/` for a free number before `make new N`.
5. **Look at the result**: a capture in the editor and others of the battle. What was placed and is not seen is a bug to fix, not to hide.

**Scenes for videos** are written as code too. The agent writes what they need, without waiting for a tool:
- A short one is a script of `sandbox/`: `fixeddt 0.0333`, `hud off`, `cam pose` for each shot and `order`, `spawn`, `explode` for what happens. A video is `frames 1` and a numbered `screenshot` each time, written by a small Python script (`sandbox/graphics_shots.py` is an example), and joined with `ffmpeg` at 30 fps.
- One that stays in the game is a module such as `touchdown.rs` or `assault.rs`: shots and actors by time, paths with `track.rs`, `seek S` to go to any second, and a tour in `sandbox/`.

## Mandatory Session Start and End Protocol
1. **When starting ANY session**: read [PENDING.md](PENDING.md) and [LASTCONTEXT.md](LASTCONTEXT.md) before planning or touching code.
2. **When closing a milestone or session**: update both.

## Context
**Wiel RTS** is a 3D tactical game in the style of *Men of War*: you control one soldier in third or first person, or the whole squad from the command view. It has twenty-six maps, two labs, for physics and water (`Esc` → `LABS`), vehicles, drones and cinematics. It has to run well on low-end PCs. The executable (`target/release/wiel_rts.exe`) is self-contained: models, textures and sounds are inside it.

`TOASTER` and `PHOTOREAL` are the engine's two graphics modes: the fast one and the detailed one. The presets from `LOW` to `MAXIMUM` are PHOTOREAL with the advanced renderer (`Quality` in the engine, [docs/GRAPHICS.md](docs/GRAPHICS.md)); without it, both modes must keep looking the same.

## Architecture

For performance work, read [Performance architecture and rollout](docs/PERFORMANCE_ARCHITECTURE.md) and the engineering principles below. Check the current phase in [PENDING.md](PENDING.md). The proposed scheduling policies are experiments until measured in the game.

```text
src/main.rs              # winit 0.30 event loop, command-line options, telemetry in the window
src/alloc_meter.rs       # Counts heap allocations per frame, only in tests and with `alloc-meter`
src/game/
├── ids.rs               # MapId and MeshId
├── content.rs           # Registers rigs, creatures and characters in the engine
├── lighting.rs          # Light and sky of each map
├── models.rs            # MeshId -> generator and properties (LOD, shadow, water) + budget and winding tests
├── models/              # assets (embedded glTF), soldier, officer, carbine, weapons, arsenal (the 26 weapons of PHOTOREAL, traced over photographs), blender (reads what `tools/blender-lab` writes), firearms (magazines), arms (shotgun, launchers, revolver, sniper rifle, knife, grenades), zombie, xeno, props, dropship, terrain,
│                        #   vehicles, carrier, jungle, antarctica, city, beasts, refinery, drones, fortress, flak, jets, landing,
│                        #   downtown (WALL STREET buildings), traffic (cars, Humvee, truck),
│                        #   chassis (vehicles as a body and its wheels), fleet (detailed sedan, taxi, bus, ambulance, fire engine), family (hatchback, SUV, van), tank, sherman (medium tank of 1944), checkpoint (small fort and checkpoint), lettering (letters and signs),
│                        #   bigcity (houses, harbor, park, district layout), civic (police station, hospital and mall of BIG CITY; their insides in rooms/civic.rs), far (simple versions of buildings), city_meshes (derived meshes, after MeshId)
│                        #   catalog (size, budget and builder of furniture, goods and food; `Placed`), furniture, food
│                        #   town (plans and meshes of the TOWN buildings, bulldozer)
├── shaders/             # anim_zombie, anim_xeno, anim_beast (animate() of each rig)
├── mod.rs               # Game orchestration, controls and loop
├── world.rs             # Maps: EARTH OUTPOST, LV-426, NEON SQUARE, BLACKSTORM, LV-2, OPEN SEA, LOST VALLEY, ANTARCTICA, FORTRESS ISLAND, WALL STREET, BIG CITY (with people or deserted), TOWN, RED MESA, TERRAFORMATION, PROVING GROUND (world/proving.rs) and OMAHA BEACH (world/normandy.rs) (world/town.rs: floors, stairs, windows and which insides are drawn; world/city.rs, blackstorm.rs, refinery.rs, carrier.rs, jungle.rs, antarctica.rs, fortress.rs, wallstreet.rs, bigcity.rs); world/hull.rs: boxes of everything on wheels, to stand on, climb and dodge it; world/edit.rs: the editor's changes to objects
│                        #   world/open.rs: the two open maps, their vegetation by blocks and the floor plan of the hive; world/built.rs: what has been built, with doors and interiors
├── build.rs             # Construction mode: structures, building sites, turrets, mines and gates
├── crafted.rs           # Models made for the map that is open: places in the list of meshes, kits and files in `maps/custom<N>/models/`
├── crew.rs              # Workers: engineers, androids and colony staff
├── cabin.rs             # Inside of the dropship: walking, seats, controls and ramp
├── voyage.rs            # HIVE WORLD: hangar, space flight, crossing of the atmosphere, landing and HUD
├── fauna.rs             # HIVE WORLD fauna, a function of time: drifters, flocks and crawlers
│                        #   models/starship.rs (big ship, rooms by seed), models/hive_world.rs (planet by seed: relief, rivers, hive, palette, fauna), world/hive_world.rs
├── amoeba.rs            # CHIMERA OUTBREAK from the front menu: Lake Valley, playable organism and swarm (amoeba/, amoeba_hud.rs, world/amoeba.rs, models/amoeba.rs)
├── chimera.rs           # CHIMERA OUTBREAK: infection, spores, biomass, brood sacs, heart and HUD (chimera/landing.rs: the two ships that bring colonists and marines)
│                        #   ground and lake in models/chimera.rs, creatures in models/chimera/flesh.rs, colony in world/chimera.rs, how they move in zombie/instinct.rs
├── nests.rs             # Chambers of the TERRAFORMATION and HIVE WORLD hives: who lives in each one
├── outpost.rs           # Joins the above with the game: keys, turret fire, rooms and HUD
├── touchdown.rs         # TERRAFORMATION cinematic: the big ship and its two escorts
├── cinematic.rs         # Dropship landing cinematic on LV-426
├── xeno_drop.rs         # XENOMORPH PRIME: cinematic of the combat drop (world/xenoprime.rs: colony complex and hive; models/xenoprime.rs: ground and creatures)
├── arrival.rs           # LV-2 cinematic: mothership, colony, refinery
├── assault.rs           # Night assault on FORTRESS ISLAND (182 s): shots, actors, AC-130, night and thermal vision, paratroopers; afterwards, supporting armor
├── dday.rs              # Battle of OMAHA BEACH, the same in the cinematic (59 s) and when playing: waves of boats, infantry by stages, 88 mm guns, replacements for the nests, mortars, naval fire and smoke
│                        #   models in models/normandy.rs (terrain, boats, bunkers, obstacles) and models/ww2.rs (1944 weapons, helmets and webbing)
├── jets.rs              # Vertical takeoff fighters and their circuit (OPEN SEA and FORTRESS ISLAND)
├── flak.rs              # Anti-aircraft batteries
├── harm.rs              # Conditions of a body (wet, fuel, fire, poison, toxins, radiation) and wounds of the legs (docs/ENVIRONMENT.md)
├── hazards.rs           # Surfaces on the ground, drums with something inside and thrown cans
├── gore.rs              # Bodies torn apart: pieces and blood (zombie/flesh.rs: wounds of the hostiles; zombie/climb.rs: climbing and heaps)
├── gadgets.rs           # C4, incendiary and gas charges, claymores and sentry guns (world/proving.rs: the map to try them)
├── munitions.rs         # The player's hand grenades, 40 mm grenades and guided missiles
├── ordnance.rs          # Tracers, rockets, missiles, countermeasures, explosions and smoke
├── track.rs             # Smooth paths through timed points
├── insertion.rs         # Arrival of the squad in two helicopters (`plan` per map)
├── vehicles.rs          # Black Hawk, Little Bird, V-22 and boat: handling, autopilot and squad on board (OPEN SEA)
│                        #   vehicles/wheels.rs: cars, trucks and motorcycles, and how a parked one is taken; vehicles/streets.rs: route along the streets of BIG CITY
├── graphics.rs          # Graphics presets, the page of the menu with every setting and `graphics.txt`
├── legs.rs / clip.rs    # Legs from the place of each sole (same table as tools/motion/legs.py); captured clips, their mix with the formulas and the memory of who moves (`Moves`)
├── tape.rs              # Records the bones that are drawn, for the meter of tools/motion
├── gait.rs              # Walk, run and sprint of everybody on foot, and the breath that a sprint takes
├── leap.rs / lean.rs    # Jumps and climbs of the units; sticking to a wall and leaning out of it
├── entry.rs             # The squad lines up at a door, breaches and clears the room by sectors
├── siege.rs             # HOSPITAL SIEGE: convoy cinematic, police line, gunmen and mission (world/siege.rs: the map; `mercy` in models/town.rs: the hospital)
├── hollow.rs            # HOLLOW STATION: stages of the mission, creatures out of the holes, lamps and HUD (world/hollow.rs: plan of rooms and doors; models/hollow.rs: walls, ceilings, dig and doors)
├── vault.rs             # THE VAULT: stages of the mission, growths over the valves, steam, queen and HUD (vault/scenes.rs: its cinematics; world/vault.rs: plan of rooms and gates; models/vault.rs: tubes, halls, chasms and gates)
├── exosuit.rs           # The breacher exosuit: controls, weapons, hull, cockpit and HUD (models/exosuit.rs)
├── shoulder.rs          # View over the shoulder, one of the three of `C`
├── pointing.rs          # `J`: orders to the squad at the crosshair, in first and third person (what takes a while is a `WorkOrder` of engineer.rs, kept in `Ally::work`)
├── gear.rs              # Flashlights, goggles and bodycam
├── sea_route.rs         # Routes of the boat around the carrier and the islands
├── traffic.rs           # BIG CITY traffic: lanes, traffic lights, braking and overtaking
├── crowd.rs             # BIG CITY pedestrians: sidewalks, crosswalks, fleeing and random looks (models/passerby.rs)
├── garrison.rs          # Soldiers of the military base of BIG CITY: sentries, patrols, drill, mechanics and what they shoot at
├── beach.rs             # People on the beach of BIG CITY: resting, swimming, walking, playing volleyball, and how they run and come back (world/bigcity/shore.rs: what is on the sand of each block)
├── civilians.rs         # LV-2 civilians and contamination event
├── ballistics.rs        # Hit zones (head, torso, legs)
├── nav.rs               # Pathfinding with shared flow fields; on TOWN, by floors and stairs (nav/floors.rs); on BIG CITY, 288 m windows and corner-to-corner routes
├── kits.rs              # Things with doors that open and glass that breaks: taxi, ambulance, fire engine and house (models/kits.rs reads assets/models/kits; `World::yard`: their doors and floors)
├── effects_lab.rs       # EFFECTS LAB: sets off its explosions by turns (models/effects_lab.rs: ground, bays and boards; world/effects_lab.rs: what stands there)
├── model_lab.rs         # MODEL LAB: what the models of tools/blender-lab do (model_lab/drill.rs: drills of the marines; model_lab/golem.rs: clips of the golem; models/model_lab.rs: import and signs; world/model_lab.rs: the yard)
├── ragdoll.rs           # Bodies that fall: 13 points, the pool, bullets, blasts and the bones that are drawn; the same steps in C17 are in csrc/phys/phys_ragdoll.h. `ragdoll/form.rs`: who it is and how it is drawn
├── soil.rs              # Craters and broken ice while playing: which blasts and weights change the ground, and what goes down with it (models/craters.rs: shapes and tiles; models/ice.rs: cells of the lake, cracks and plates; models/relief.rs: how `terrain_height` knows)
├── dice.rs             # Chance (`dice()`, fixed in tests) and `shared!`, for switches of the whole game
├── tumble.rs / shock.rs # Somebody alive as a ragdoll, from the fall until they get up; what a blast does by distance, power and weight
├── thrown.rs / wounded.rs # The squad and the player: thrown by blasts, wounded who crawl, held down by hostiles (zombie/stumble.rs, zombie/wounded.rs: the hostiles)
├── ruins.rs / debris.rs / struts.rs # Walls that break by panels, their rubble and what holds each part (world/town/breach.rs, models/town/panels.rs; the same search in csrc/phys/struct_graph.h)
├── limp.rs              # The dead of the maps as ragdolls: who gets a body, what pushes it and the ground under it
├── lab.rs               # PHYSICS LAB and WATER LAB: experiments, keys and HUD (lab/stations.rs: stations of the PHYSICS LAB and their desks; lab/solver.rs: experimental solver with buoyancy; lab/water.rs: waves, current and whirlpool; models/lab.rs, models/water_lab.rs, world/lab.rs, world/water_lab.rs). The rest of the game does not use them
├── editor.rs            # Map editor: selection, transforms, undo, clipboard, export (editor/ui.rs: widgets; panel.rs: bar and tabs; pointer.rs: mouse and keys; scene.rs: outlines and help; tools.rs: brushes; palette.rs: models; file.rs: saved file)
├── highrise.rs          # The buildings of BIG CITY for the player and the squad: orders to a roof, doors, lifts and HUD (world/bigcity/inside.rs: doors, roofs and the only inside; models/rooms.rs: floors and roofs of each model; models/panes.rs: windows with a room behind)
├── custom.rs            # Maps made in the editor: settings (`Set`), what is placed (`KINDS`), light of each map and saved text (custom/folder.rs: files of a map; custom/dials.rs: sliders; custom/rules.rs: waves, mix of enemies and bosses)
├── workshop.rs          # Joins those maps with the game: creating, opening, units in place, goals of a mission, sending the sculpted ground
├── weather.rs           # Rain, snow, ash, leaves, sandstorm and clouds of those maps
│                        #   ground in models/custom.rs, world in world/made.rs, brushes in editor/tools.rs
├── drones.rs            # Gun and missile drones
├── haul.rs              # What the player lifts, throws, drags and carries (world/loose.rs: loose crates and drums; zombie/bodies.rs: bodies of the hostiles)
├── medevac.rs           # Medical vehicles, infirmary and first aid of the player (allies/rescue.rs: bleeding, rescues by the squad and what a medic does)
├── items.rs             # What units carry: weight, size and the grid of a backpack (`Pack`, without heap)
├── loot.rs              # Things on the ground and belongings of the dead: places, drawing and rules to pass them
├── bag.rs               # Inventory screen (`I`)
├── hud.rs               # Compass and motion detector
├── blackstorm.rs        # Operation Blackstorm: cinematic, storm, lightning and machine stages
├── console.rs           # Sandbox console for agents (scripts / stdin / captures / bench)
├── cover.rs             # Places behind objects, from the colliders of the map, and how much of a body they hide
├── senses.rs            # Sight, angle and hearing of each unit; noises; how much somebody shows
├── squad.rs             # What each allied soldier decides, targets, turns to move and radio (docs/TACTICS.md)
│                        #   squad/evade.rs: giving ground to what only bites; squad/follow.rs: how the squad goes with the player
├── placing.rs           # Placing soldiers in the command view: drag of the right button, preview and silhouettes
├── tactics.rs           # Joins the three above with the game: stealth, orders to cover, cones and HUD
├── wits.rs              # Levels of intelligence of the hostiles: how each kind chases, searches and warns (docs/ENEMIES.md)
├── stalker.rs           # The creature that hunts by its senses and its director (docs/ENEMIES.md)
├── infection.rs         # Bites that infect, fever, treatment and the dead that get up
├── agent_link.rs        # Local port where an agent asks for the map that is edited, and its pictures
├── mapfile/             # Layer of the agent: shape of its files, validator and changes of the ground that can be taken back (editor/agent.rs puts it on the map; mapfile/brush.rs: woods and lines; editor/presence.rs: the drone and the view of the agent)
├── allies.rs            # AI allied squad + RTS selection and orders
├── weapons.rs / shop.rs
├── menu.rs             # Main menu (`Game::open_front`), pause menu, their pages and the dialogs that ask before losing something
├── mapcard.rs          # Card of each map: kind, what it is about and its drawing
├── ui.rs               # Style of the whole interface: palette, text, panels, rows, buttons, bars, keys, notices, alerts, cinematic bands and dialogs
├── soldier.rs           # Shared marine pose (arm IK, feet on the ground) + FPS arms
├── sound.rs / sound/bank.rs # Game events -> sounds; synthesis of effects and ambiences
├── player.rs            # WASD movement, aiming, firing, dash
├── zombie.rs            # Waves of zombies (Shambler, Runner, Brute) and soldiers with rifles, AI and separation
└── effects.rs           # Emissive tracers, bouncing particles and 2D tactical HUD
assets/models/           # Generated .glb files (embedded with include_bytes!), stl/, REFERENCES.md
assets/characters/       # Converted characters
assets/motion/           # Converted motion capture (.clip) and its licenses
csrc/                    # C17 kernels, feature `c-kernels`, on by default (build.rs, src/game/kernels.rs is their door)
│                        #   wiel_kernels.h: everything that crosses; simd.h: eight floats on AVX2, SSE2 or plain C; phys/: solver and water of the labs
sandbox/                 # Tour and measurement scripts
tools/                   # Model generator (SDF -> glTF + STL), character converter, blender-lab (models as Blender scripts), studio-models (models for the sculptor of Wiel 3D Studio) and vgpu-lab (draws them without a window)
bench/realmap/           # Compares the game with Three.js on the same frame
```

## Sandbox for Agents (debugging without mouse or keyboard)
The executable accepts commands between frames. Run it from the root of the repo: the `sandbox/...` paths are relative to it. Every answer goes to stdout with the prefix `[console]`.
- `wiel_rts.exe --script sandbox/gfx_tour.txt` runs a script (one command per line, `#` comments).
- `--console` reads commands live from stdin; `--exit-after-script` closes at the end; `--novsync` uncaps FPS for measuring.
- Key commands: `map earth|lv426|xenoprime|city|blackstorm|lv2|carrier|jungle|antarctica|fortress|wallstreet|bigcity|emptycity|town|desert|terraformation|hiveworld|chimera|proving|siege|hollow|vault|dday`, `gfx toaster|photoreal|low|medium|high|ultra|maximum`, `gfx set NAME VALUE`, `gfx info`, `tod day|sunset|night`, `cam pose EX EY EZ TX TY TZ`,
  `cam fps|tactical|free`, `wait S`, `frames N`, `screenshot path.png` (read directly from the GPU),
  `stats`, `bench S`, `god on`, `freeze on`, `fixeddt 0.016`, `spawn N`, `weapon 1-26|melta` (14 to 26: the 1944 ones), `stance stand|crouch|prone`, `orbit YAW PITCH`, `allies N`, `select all`, `order X Z`, `skip`, `quit`. `help` lists everything.
- Graphics (`docs/GRAPHICS.md`): `menu graphics` opens the page, `sandbox/graphics_shots.py` writes a script with the same places in several presets and `sandbox/bench_graphics.txt` measures them. A new setting is a row of `SETTINGS`, with every preset among its values.
- Simulated smoke: `gfx set smokesheets 0|1` goes from the soft puffs to the explosions and fires of `tools/smoke-lab` (see its README). `Ordnance::explosion` and `blaze` start them; a puff marked `plume` is only drawn where there are none. `explosion` is for what burns and `burst` for charges, which throw up the earth of `ground_soil` (`sandbox/smoke_kinds_tour.txt`). `sandbox/smoke_sheets_tour.txt` captures both and `sandbox/bench_smoke_sheets.txt` measures them in turns.
- EFFECTS LAB (`map fxlab`): the newest effects in one place. `O` sets off the next explosion and `U` stops them; `fxlab auto on|off` and `fxlab blow 0-4` do it from a script. A new effect is a row of `BAYS` in `models/effects_lab.rs`. `sandbox/effects_lab_tour.txt` captures it.
- Snow and ice of ANTARCTICA: `gfx set snow 0|1` goes from the plain color to `MAT_SNOW` and `MAT_ICE` of the engine. `sandbox/snow_ice_tour.txt` captures them, plain modes included, and `sandbox/bench_snow_ice.txt` measures them in turns.
- Models: `outfit marine|marine2|desert|officer|police|police2|gi|wehrmacht`, `tpose on|off`, `inspect on|off` (only the weapon), `yaw R`, `hud on|off`, `cam lens FOV NEAR`. `sandbox/officer_tour.txt` captures the officer in T-pose, close-ups and armed; `sandbox/carbine_tour.txt` captures their carbine.
- `models textured|procedural` switches the soldiers; `sandbox/characters_tour.txt` captures the textured ones.
- `--headless --script X` captures without a window; `lineup`, `cam hostile N` and `cam prop crate|spire|egg|tree|sandbag|barrel|ruinwall N` frame models.
- Performance: `--size 1920x1009` sets the size, `--gpu-timing` measures each GPU pass, `bench S [file.csv]` reports frame pacing and the worst frames,
  `omit PART..` removes parts of the main pass and `abshaders ROUNDS DIR..` compares shader folders in a single process (with `--novsync`).
  `--shader-dir DIR` reads the shaders from disk. `sandbox/bench_squad.txt` imitates a real game. Do not compare GPU times between runs: the clock frequency varies.
- Memory: a build with `--features alloc-meter` has `allocs FRAMES [EVERY]`, the heap allocations of each part of the frame, and with `EVERY` also who makes them. `sandbox/allocs.txt` measures three maps: `game_p50` has to stay at 0. What the engine and `wgpu` ask for is counted apart (`src/alloc_meter.rs`).
- Sound: `volume 0-100`, `soundcheck` (level and cost), `dumpsounds DIR` (exports the WAVs) and `--mute`. `--headless` does not open audio.
- `dumpscene DIR` exports the current frame (geometry, textures, instances) and `bench/realmap` compares it with Three.js on the real GPU; method and limits in its README.
- `plants simple|detailed` swaps the trees and palms of PHOTOREAL (`models/foliage.rs`) for those of TOASTER (`models/jungle.rs`) until the map changes. `sandbox/bench_foliage.txt` measures them in turns and `sandbox/bench_art_shaders.txt` measures the leaves and the sky of the engine.
- `cargo build --profile iter` builds in ~15 s for iterating; final figures come from `--release`.
- `sandbox/lv2_tour.txt` tours LV-2. `aim N head|torso|legs`, `sights on|off`, `fire`, `key`, `mouse X Y [left|right]`, `cam command`, `allies N [rifle|smg|gunner|medic]`, `wound N` and `drone gun|missile` test combat and squad.
- Without arguments the game opens on the main menu; `earth`, `lv426`, `city`, `blackstorm`, `lv2`, `carrier`, `jungle`, `antarctica`, `fortress`, `wallstreet`, `bigcity`, `emptycity` (the same city without traffic or people), `town`, `dday`, `desert` or `terraformation` choose another map. With `--script` or any other argument it starts on EARTH.
- `sandbox/city_tour.txt`, `blackstorm_tour.txt`, `carrier_tour.txt`, `jungle_tour.txt` and `antarctica_tour.txt` tour those maps; `sandbox/bench_big_maps.txt` measures the four big maps.
- `sandbox/wallstreet_tour.txt` tours WALL STREET and `sandbox/bench_wallstreet.txt` measures it against NEON SQUARE. The measurements of streets and buildings come from `models/downtown.rs`; burning cars and smoke, from `World::fires`.
- BIG CITY (`map bigcity`): `cross X Z` makes the player run along the streets to a point (on any map on foot), `city` reports blocks, memory and loading delay, and `city detail 0-2|auto` forces a version of the buildings. `sandbox/bigcity_tour.txt` captures it and `sandbox/bench_bigcity.txt` crosses it from end to end and compares it with WALL STREET (about 4 minutes; use `--maps` with an empty folder). `bench` reports the frames that load blocks separately.
- On BIG CITY `World::props` is empty: colliders are walked with `World::colliders` and `World::near`, never through `props`. The map editor does not open there.
- BIG CITY is 31 x 31 blocks: `district()` in `models/bigcity.rs` says what each one is, and the old town starts at block `OLD`. `sandbox/around_city_tour.txt` captures what is around it; `sandbox/nightlife_tour.txt`, the doors, the lift and the bars.
- Buildings of BIG CITY: `sites [N]` lists the closest ones, what is open and where the squad is; `roof SITE` sends the selected soldiers to a roof and `enter SITE [FLOOR]` puts the player inside. `sandbox/interiors_tour.txt` captures windows, insides and roofs; `sandbox/bench_interiors.txt` measures them.
- On BIG CITY only the building where the player is has an inside (`City::visit`), with three floors at most, in reserved memory. The height of the feet is `Player::height`, `Ally::lift`; `World::settle`, `tread` and `rest` already know about floors and roofs. `City::way` says how to go between the street, a roof and a room.
- Homes, offices and shops of BIG CITY: `models/rooms/homes.rs` (houses and flats) and `models/rooms/work.rs` (offices, and `Trade`: what the shop of a building sells, from its seed; `sites` says it). Furniture is placed with `against` and `somewhere`, which look for a place along a wall away from doors and windows, and `clear` never lets it close a way. `sandbox/homes_tour.txt` and `sandbox/shops_tour.txt` capture them.
- Public buildings of BIG CITY: `enter police|hospital|mall [FLOOR]` puts the player inside. Their plans are drawn by hand in `models/rooms/civic.rs`, with the axes of the building (front at z = 0, looking to +Z; the hall of the stairs at the left). `bigcity::civic` says which blocks have one. `sandbox/civic_tour.txt` captures them and `sandbox/bench_civic.txt` measures them.
- Military base of BIG CITY: `enter barracks|mess|command|armory` puts the player inside (`models/rooms/barracks.rs`; `quarters_at` in `world/bigcity.rs` says what each one is) and `base [on|off]` reports or removes its soldiers. `sandbox/base_tour.txt` captures it.
- Beach of BIG CITY: `beach [on|off]` reports or removes its people and `cam bather lounge|towel|sit|talk|wade|tread|swim|stroll|play|lifeguard` frames the closest one. The parasols, towels, courts and huts come from `shore::plan`, and so do the places of the people: change them there. `sandbox/beach_tour.txt` captures it.
- Highways of BIG CITY: they are on viaducts over the streets, and the road at ground level goes on under them. Their shape, heights, walls and ramps come from `models/viaduct.rs`; `world/bigcity/viaduct.rs` puts them in the world. What is up there is not in the solids nor in `terrain_height`: use `World::hold` and `World::road` for wheels, `World::settle` and `World::tread` on foot, and `World::on_highway` to ask. `Hull::pos.y` says at what height a car is: whoever compares cars on the plane has to look at it too. `sandbox/highway_tour.txt` captures them.
- A model of BIG CITY marks its glass with the part `panes::PANE` (`downtown::panes`), and `panes::furnish` turns it into rooms (`Vertex::room_part` in the engine). If a facade changes its floors or windows, update its `Style` in `models/rooms.rs`.
- TOWN (`map town`): `town` lists the buildings and reports how many insides are drawn, `garrison BUILDING FLOOR [windows]` sends the selected soldiers (the roof is one floor more), `storey N|all` cuts the floors in the command view and `tp X Z Y` puts the player on a floor. `sandbox/town_tour.txt` captures it.
- Craters (SNOW TOWN, EARTH OUTPOST and ANTARCTICA): `crater X Z [POWER]` digs one and `ground info|restore` counts them or fills them. There is none under streets nor foundations, and forty at most: the oldest one fills up. `terrain_height` already counts them and `models::natural_height` does not. Whoever keeps something lying on the ground looks at `Soil::moved`, or is called from `Game::dig` as the bodies are. `sandbox/craters_tour.txt` captures them and `sandbox/bench_craters.txt` measures them. Their mesh goes after the grounds in `MeshId`, so the engine draws it first and what it covers is not shaded: `omit order` is the old order and `sandbox/bench_ground_order.txt` measures both.
- Ice of SNOW TOWN: `ice crack|break X Z [R]` cracks or opens it, `ice tank X Z` leaves a tank on it, and `ground info|restore` counts and closes the holes. It holds 450 kg (`ice::HOLDS`): people walk on it, and cars, tanks, giants and the exosuit do not last. In a hole `terrain_height` is that of the feet of whoever floats (`ice::AFLOAT`); ask `relief::is_hole`. A hole closes the paths with `Nav::drown`. `sandbox/ice_tour.txt` captures it and `sandbox/bench_craters.txt` measures it too.
- SNOW TOWN (`map snowtown`): from afar a whole house is one mesh (`Part::Far` in `models/town.rs`, made from its own plan), only with the advanced renderer; `town far METERS|0` changes the distance and `sandbox/far_houses_tour.txt` captures both. The commands of TOWN (`town`, `garrison`, `storey`, `tp`) and the kits of MODEL LAB work here too: it is the only map with both `World::town` and `World::yard`. Its houses are `Kind::Lodge0` to `Lodge9`, each one from its seed in `lodge` (`models/town.rs`); with a sloped roof (`Plan::gable`) there is no way up to it (`Plan::flights`). On the frozen lake the feet are at height 0 and only the mesh goes down to the bottom; the ice is `MAT_GLASS`. `sandbox/snowtown_tour.txt` captures it and `sandbox/bench_snowtown.txt` measures it against TOWN.
- On TOWN the height of the feet is `Player::height`, `Ally::lift` and `ZombieManager::lift` (0 on the other maps). To move somebody use `World::settle` and `World::tread`; for paths, `Nav::steer_to`. Buildings are described by pieces in `models/town.rs::plan`: the mesh, the colliders, the bullets and the paths come from there.
- Motion: `tools/motion/check.py FILE..` says whether a `.clip` or a recording moves well; **nobody loosens its limits**. `motion record FILE SECONDS [X Z]` records the player, whom `cam person N` looks at or the closest one to a point; `sandbox/motion_record.txt` records every pace. `clips on|off` and `legs planted|sliding` compare; `pair NAME|off` puts a formula and a clip side by side in ANIMATION LAB (`sandbox/clips_tour.txt`). `tools/motion/convert.py` makes the clips: the originals never go in the repository.
- Whoever walks takes its phase from `gait::pace` (or `of_height`) and its stride from `gait::stride`: with any other cadence the feet slide.
- BIG CITY traffic and pedestrians: `traffic N|off`, `crowd N|off`, `cam person N` and `cam car bus|school|truck|police|ambulance|fire`. `sandbox/fleet_tour.txt`, `sandbox/traffic_tour.txt` and `sandbox/people_tour.txt` capture them; `sandbox/climb_tour.txt` captures climbing.
- XENOMORPH PRIME (`map xenoprime`): `seek S` jumps within the cinematic. `sandbox/xenoprime_tour.txt` captures the shots, the colony and the creatures.
- HOSPITAL SIEGE (`map siege`): `siege` reports the gunmen left, `seek S` jumps within the cinematic. `stack [DOOR]`, `breach` and `entry` drive an entry on any map with doors. `sandbox/siege_tour.txt` and `entry_tour.txt` capture them; `lean_tour.txt` captures leaning (`tilt AMOUNT|off`).
- HOLLOW STATION (`map hollow`): `hollow stage 0-4|doors|count S|info` goes to a stage of the mission, opens every door, sets the countdown and reports. The walls, the ceilings, the colliders and the doors come from `ROOMS` and `WAYS` in `world/hollow.rs`; its test says whether everything can be reached. `sandbox/hollow_tour.txt` captures it and `sandbox/bench_hollow.txt` measures it.
- THE VAULT (`map vault`): `vault stage 0-10|scene S|count S|hull N|info` goes to a stage of the mission, moves within a scene, sets the countdown or the hull and reports. Everything of the map comes from `ROOMS` and `WAYS` in `world/vault.rs`. `sandbox/vault_tour.txt` captures it and `sandbox/bench_vault.txt` measures it.
- The exosuit takes the whole input: `Game::step` runs `work_suit` and gives the rest of the game an `InputState` with only the view and `Esc`. While `Player::hull` is over 0 it takes the damage; `Player::tall` raises the eyes, and who is that tall is not pounced on (`Prey::heavy`).
- Orders at the crosshair: `point on|off|next|click|info` and `look YAW PITCH`. `sandbox/pointing_tour.txt` captures them. A new job is a `WorkOrder`: its place in `Game::place_for`, what it does in `Game::work_squad`, and it is given with `Game::send_worker`. `Ally::order` cancels it.
- Closed places (`ZombieManager::closed`, only HOLLOW STATION): every `Prey` is `stealth`, so hostiles only know what they sense, and the squad only what `ZombieManager::known` says. `zombie/lurk.rs` has the ducts, the ceilings and the stalking; its rooms and holes come from `world/hollow.rs`. `hollow info` counts what the aliens do, `hollow wall|ceiling [METERS]` poses one and `sandbox/lurk_tour.txt` captures them. `World::in_sight` forgives 0.6 m before the target on the other maps and almost nothing here.
- The view over the shoulder is `cam shoulder`. For the engine that view is first person (`Camera::is_fps`): ask `Game::through_eyes` or `Player::behind` when it matters whether the body is in sight. Ceilings that stop bullets but nobody's way go in `World::overhead`.
- RED MESA and TERRAFORMATION (`map desert|terraformation`): `build ROLE X Z [QUARTER] [done]` places a structure (with `done`, finished), `build on|off` opens the mode, `wave` calls the wave, `outpost` reports and `hive M|a..g|Q` takes you to a chamber of the hive. `cam hostile scarab|mantis|worm|tyrant|queen` frames a creature. `sandbox/desert_tour.txt`, `terraformation_tour.txt` and `hive_creatures_tour.txt` capture them; `sandbox/bench_open_maps.txt` measures them.
- On those two maps what has been built is not in `World::props` but in `World::built`: walk the colliders with `World::colliders` and `World::near`. `Nav::touch` rebuilds the paths of an area.
- HIVE WORLD (`map hiveworld`): `--planet N` chooses the planet (random at each launch, 1 with `--script`). `voyage hangar|space PCT|sky|site 0-2|river|info` jumps along the trip and `hive M|a..g|Q` works here too. The ship is at 1500 m over the same map: `voyage::in_space` and `voyage::on_deck` say where something is. `sandbox/hive_world_tour.txt` and `dropship_tour.txt` capture it; `sandbox/bench_hive_world.txt` measures it against TERRAFORMATION.
- CHIMERA OUTBREAK from the front menu (`map amoeba`): `amoeba skip`, `amoeba view first|third|rts`, `amoeba dive Y`, `amoeba drive alpha|unit N|host N` and `amoeba info` control the playable organism. See `src/game/amoeba/sandbox.rs` for the other commands, `sandbox/amoeba_tour.txt` for staged scenes and `sandbox/bench_amoeba.txt` for the allocation and frame measurements.
- CHIMERA OUTBREAK (`map chimera`): `chimera wake|open|kill|dose N|info` wakes up the organism, opens its sacs, kills it, sets the infection of the player and reports. `sandbox/chimera_tour.txt` captures the landing, the creatures and the outbreak. `cam hostile amalgam|sower|harpy|lurker|sac|heart` frames a creature.
- What flies, swims or digs uses `ZombieManager::lift` too (over 0 in the air, under it below) and moves in `zombie/instinct.rs`. Whoever is under the water or the ground is `hidden`: it is not in the grid, so nobody aims at it nor hits it.
- Vehicles that burn ([docs/VEHICLE_DAMAGE.md](docs/VEHICLE_DAMAGE.md)): `garage burn`, `garage fuel PERCENT` and `garage` on PROVING STATION. Whoever makes heat calls `Game::warm_vehicles` or `scorch_vehicles`. `sandbox/vehicle_fire_tour.txt` and `extinguisher_tour.txt` capture them.
- Environment (`docs/ENVIRONMENT.md`): `spill STUFF X Z [R]`, `torch X Z`, `explode X Z [R DAMAGE [charge]]`, `cripple REACH|player|squad`, `plant KIND X Z [YAW]`, `deploy KIND X Z`, `pack any X Z`, `detonate`, `hazards`, `gadgets`, `horde infected|aliens N X Z` and `quiet` (no hostiles nor waves). `sandbox/environment_tour.txt` captures them on PROVING GROUND (`map proving`); `sandbox/bench_environment.txt` measures them.
- A drum holds something according to its color (`hazards::inside`): give an empty one a tint without a clear color. A torn body (`Ally::torn`) is `hidden` and cannot be carried nor raised. Damage to a hostile goes through `ZombieManager::hurt`, and to legs through `hurt_legs`.
- Blows on the hostiles (`zombie/jolt.rs`): `foe KIND X Z [alien]` places one with ten times its health and `hit N ZONE DAMAGE [BULLETS]` shoots it. Where a blow went travels in the low three bits of the flash of `CreatureInstance`, which the three `anim_*.wgsl` read in `blow_of`: change the marks in all of them. A new `ZombieKind` needs its kilos in `ZombieKind::weight`. `sandbox/hits_tour.txt` captures it.
- Throws: `throw SECONDS` lets go of what the hands hold as if the button had been down that long, and `sandbox/grab_tour.txt` captures the station GRAB, whose things are props of the map and not bodies of the solver. How much each model hurts is `catalog::hardness`.
- PHYSICS LAB (`map lab`): `lab balls N [X Z]|crates N [X Z]|blast X Y Z|gravity G|ice on|off|sleep on|off|backend rust|c17|station NAME start [N]|clean|reset|less|more|go|slow on|off|clean|reset|info`. `lab station` lists the stations and `sandbox/lab_stations_tour.txt` captures them; a new one is a row of `STATIONS` in `lab/stations.rs`, whose test presses its buttons a hundred times. `sandbox/lab_tour.txt` captures it and `sandbox/lab_bench.txt` measures the solver. If objects are moved with the editor, `T` rebuilds the lab's colliders.
- Ragdolls (`ragdoll.rs`): `lab station ragdolls start 1|2|3` blasts, drops or throws people down the stairs. A rule of how they move is written twice, in Rust and in `csrc/phys/phys_ragdoll.h`; the test `all_of_them_agree` compares them. Whoever stands still costs nothing until something wakes them. On the maps (`limp.rs`), `ragdolls on|off` reports or goes back to the death of before and `fell [REACH]` kills hostiles and passersby around the player; `sandbox/dead_tour.txt` and `dead_places_tour.txt` capture them and `sandbox/bench_dead.txt` measures them. Who owns bodies keeps an `Id` and calls `Limp::follow` each frame. `sandbox/ragdolls_tour.txt` captures those of the lab and `ragdolls_side_by_side` measures both.
- Flights: `hurl N X Y Z` throws a hostile alive. Whoever throws somebody uses `Tumble::fall` and calls `follow` once per frame; what a blast does is asked to `Shock::level`. A creature with a ragdoll is a `Species` with its joints in `models/remains.rs`: if its model changes, change them too. `sandbox/flight_tour.txt`, `wounded_tour.txt` and `knockdown_tour.txt` capture them.
- Walls that break (TOWN and SNOW TOWN): `breach X Z [Y] [POWER]` and `building info|restore`. `sandbox/breach_tour.txt` captures them and `sandbox/bench_breach.txt` measures them.
- New marines: `outfit new|old` changes the squad and `outfit recruit 1-12` dresses the player. `sandbox/new_marines_tour.txt` captures them.
- C17 kernels ([docs/C_KERNELS_PLAN.md](docs/C_KERNELS_PLAN.md)): the feature `c-kernels` is on by default and both labs start in C17; `cargo build --no-default-features --features cpu-assist` leaves only Rust, and that build has to keep working (CI checks it). `M` or `lab backend rust|c17` changes who steps both labs, without moving anybody; `sandbox/lab_backends.txt` compares them. Compare costs only with `side_by_side` in `lab/solver.rs`, which takes turns: the clock of a laptop drifts more than the difference. A struct of `wiel_kernels.h` is written again in `kernels.rs`: change both and `WK_ABI`. In C use `wk_min`, `wk_max` and `wk_floor`: MSVC calls a library for `fminf`, `fmaxf` and `floorf`.
- MODEL LAB (`map modellab`): `modellab act 0-11|golem 0-6|at SECONDS|turn DEGREES|play|car parked|siren|drive` says what each model does; `at` stops the time there. `modellab doors open|shut` and `modellab glass break|mend` work the kits, and `sandbox/kits_tour.txt` captures them. A kit is only placed at quarter turns. Panes use `MAT_GLASS` of the engine (0.1.12). `sandbox/model_lab_tour.txt` captures it. Its models are Python for Blender: edit them in `tools/blender-lab` (see its README), never the `.glb`, the `.chr` nor the `.tex`. Those named `studio_*` come from `tools/studio-models`, made by `wiel_studio sculpt` without Blender nor graphics card; `sandbox/studio_models_tour.txt` captures them beside the others.
- WATER LAB (`map waterlab`): the same commands and `lab waves H|current X Z|whirl on|off [X Z]|style standard|golden|sapito`. `sandbox/water_lab_tour.txt` captures it and `sandbox/water_styles_tour.txt` compares the standard formulas with the author's. In public texts they are called "the author's formula", never "invented" or "novel".
- Tactics (`docs/TACTICS.md`): `stealth on|off`, `cones on|off`, `soldiers N DIST` (enemy riflemen in front of the player) and `tactics` (what each soldier does, who is aware, radio). `order X Z` also sends to cover. `sandbox/cover_tour.txt` and `stealth_tour.txt` capture them; `sandbox/bench_tactics.txt` measures them.
- Following: `follow close|bounds|stay [METERS]` (`F4`); `follow` alone calls the selected ones back, `hold` tells them to keep their place and cover, and `free` lets them go up to closer cover. `sandbox/follow_tour.txt` captures the three and `sandbox/bench_follow.txt` measures them. Whoever changes the shape of the map calls `World::changes.note` next to `nav.touch`.
- Placing soldiers: `place X Z FX FZ` sends the selected ones there looking towards the second point, and `place` alone prints what the preview shows. `mouse X Y right` twice drags like the player, and `sandbox/placing_tour.txt` captures it.
- Cover of the squad: `drill street|cars|house|field [still|moves|holds]` sets a fixed fight and `drill info` says how long the squad is protected, how far it walks and why, and what makes it leave its cover. `sandbox/drill_tour.txt` captures the scenes; the numbers are in `docs/TACTICS.md`. A change to how the squad moves has to improve them.
- Enemies (`docs/ENEMIES.md`): `senses sight|angle|hearing|memory|reaction PERCENT`, `senses info|reset`, `stalker on|off|info`, `infection on|off|info` and `infect PERCENT [ALLY]`. `sandbox/sneak_tour.txt`, `stalker_tour.txt` and `infection_tour.txt` capture them. The infection is on by default: turn it off to compare battles with older versions.
- A new `ZombieKind` needs its level in `Wits::of` besides its senses. Only the stalker is `Hunter`.
- The senses of a hostile are read with `ZombieManager::senses`, never with `senses::hostile`, which skips what the player regulated. The stalker is the resident of nest 253 (`HUNTER`); 254 are the units of made maps.
- `cover::find` and `cover::shelter` walk the colliders through `World::shields`, so new objects give cover without marking them. Whoever perceives goes through `Prey`: a prey with `stealth: false` is known to everybody.
- Gear and vehicles: `light on|off [squad]`, `goggles off|night|thermal`, `bodycam next|off`, `zoom 1|2`, `squad stand|crouch|prone|walk|empty`, `order X Z run`, `drive` (gets into the nearest wheeled vehicle) and `ride` (places a motorcycle and gets on). `sandbox/reload_sniper_tour.txt`, `gear_tour.txt` and `wheels_tour.txt` capture them.
- The whole suite runs on GitHub, never on the local PC (see "Git Workflow"). Locally, only the tests of what changed: `cargo test --profile iter NAME`.
- `sandbox/fortress_tour.txt` captures each shot of the assault; `seek S` jumps to any second of that cinematic. `Shift` + `J` sends the fighters to fly or to land. `Esc` → `RESTART` repeats the cinematic; `R` after dying goes straight back to the battle.
- OMAHA BEACH (`map dday`): `sandbox/dday_tour.txt` captures each shot, the landing and the shop; `sandbox/ww2_tour.txt`, the weapons and uniforms; `sandbox/bench_dday.txt` measures it against FORTRESS ISLAND. `seek S` jumps within the cinematic, `skip` simulates all of it in an instant, and `barrage` and `smoke` test the support. The tank of 1944 waits at `Dday::tank` after the landing. The Germans are `ZombieManager` soldiers with a post (`Post`): they do not move and the waves do not wait for them.
- Lifting and the wounded: `haul` reports, `haul near N|crate` goes next to somebody or something to lift, `key y on|off` is the key, `wound N`, `arrest N` and `rescue N`. `sandbox/rescue_tour.txt` captures it. A lifted prop leaves `World::props` for `World::loose` and comes back with `put_back`. Links between soldiers (`Ally::errand`, `Ally::carried`) are indices: remove soldiers only with `AllyManager::forget`.
- Catalog of models (`models/catalog.rs`): `sandbox/assets_tour.txt` captures it page by page (with `--maps` and an empty folder). A new model goes at the end of `MeshId` and of `MODELS`; no names of saved maps change.
- Weapons: `sandbox/arsenal_tour.txt` captures the 26 of PHOTOREAL from the side, in first person and aiming; `sandbox/weapons_tour.txt`, four of them in both modes and the magazines; `sandbox/grenades_tour.txt`, the smoke and stun grenades. Each weapon has two models, picked with `weapons::Detail`: the one of TOASTER is Rust (`models/weapons.rs`, `arms.rs`, `ww2.rs`) and the one of PHOTOREAL comes from `tools/blender-lab/arsenal.py`, which prints the height of its sights and of the left palm. Both share muzzle, grip and support hand; the sight line of each is in `sight_height` (test in `models/arsenal.rs`).
- Smoke: whoever makes it adds its circles in `Game::update_hostiles`, which clears `ZombieManager::haze` once per frame.
- Inventory: `bag on|off|info`, `bag at left|right N` (mouse over an item), `give ITEM [N]` and `lay ITEM X Z`. `sandbox/inventory_tour.txt` captures it. Weapons, magazines and grenades live only in `Inventory::pack`; whoever changes the pack of an `Ally` calls `stow` before and `repack` after.
- Map editor: `Esc` → `MAP EDITOR`. It saves in `maps/<map>.txt`, next to the executable (`--maps DIR` uses another folder), only the changes over the generated map, and they are always applied when that map opens. **To measure or compare captures, use `--maps` with an empty folder.** `cargo clean` deletes `target/` and the maps saved there.
- `editor on|off|add NAME X Z|select N|move X Z|turn R|scale K|copy|delete|undo|redo|save|info` drives it without a mouse; `editor press LABEL` clicks on a button, tab or section of the panel by its text. `sandbox/editor_tour.txt`, `editor_ui_tour.txt` and `start_finish_tour.txt` tour it (run them with `--maps sandbox/out/maps`).
- Maps made in the editor (`MapId::Custom`, `Esc` → `MY MAPS`): `make new N small|medium|large|huge TERRAIN GROUND [SEED]` creates one and opens the editor, `map made N` opens it; `make raise|lower|smooth|level|rough|lake|river|dry X Z [RADIUS SECONDS X2 Z2]`, `make sea X Z`, `make water up|down`, `make paint GROUND [X Z ...]`, `make set NAME VALUE`, `make unit NAME X Z [YAW]`, `make road GROUND X Z X2 Z2 [WIDTH]`, `make dry all`, `make preset clear|storm|blizzard|sandstorm|fog|ashfall`, `make name|brief TEXT` and `make info`. `sandbox/make_map_tour.txt` and `make_map_ui_tour.txt` capture them and `bench_made_map.txt` measures them. **Run them with `--maps sandbox/out/maps`, or they replace the saved maps.**
- A setting of those maps is a `Set` (a list) or a `Dial` (a slider): both are named in the file, and the names of older files keep working (`dials::from_old`). The font of the HUD only has A-Z, 0-9 and `: - ( ) / . % < > + ! &`.
- Buildings with insides on those maps are a `Mark` whose kind is `What::Building`: `World::raise_buildings` makes `World::town` from them and levels the ground (`Land::set_pads`). `Land::heights` is the land as it was sculpted, which is what is saved, and `Land::level()` the one that is walked and drawn. A building stands at `Building::base`: whoever compares heights with a floor counts from there, and `Ally::lift` and `ZombieManager::lift` are over `terrain_height`. `sandbox/buildings_tour.txt` captures them (with `--maps sandbox/out/building_maps`).
- Maps of the author that travel with the repository: `maps/`, one for each number. `wiel_rts.exe --maps maps` plays and edits them right there, so `SAVE` changes files of the repository; without it the game uses the folder next to the executable. Tests and captures never use `maps/`.
- An agent on the map that is edited ([docs/MAP_AGENT.md](docs/MAP_AGENT.md)): `agent apply|check FILE|model FILE.glb NAME [X Y Z]|undo|map|assets|selection|allow on|off|show X Z ACROSS TEXT|follow on|off|link`, and the tools `map_*` of `wiel_studio mcp`. What it makes goes in a layer of its own, `maps/<map>/agent_layer.json`: whatever changes props, marks or the ground for it goes through `Editor::patch`, never by hand, or it is saved as if it were of the author. A `Mark` with `id` over 0 is of the layer. `sandbox/agent_layer_tour.txt` captures it (with `--maps sandbox/out/agent_maps`).
- Models of one map: `map_make_model` or `agent model` adds one while the map is open, with the name `made_<name>`; `crafted.rs` keeps them in the places `MeshId::Crafted0` to `23`. Whoever makes the list of meshes again calls `crafted::send_again`. `sandbox/agent_models_tour.txt` captures it (with `--maps sandbox/out/agent_maps`).
- Each of those maps has a folder, `maps/custom<N>/`: `human_layer.json`, `heights.r16` and `paint.r8` are the author's (`custom/folder.rs`), and `agent_*` is the layer of an agent. A `maps/custom<N>.txt` of before is read while there is no folder, and never written. Everything of the author has an id (`h12`) that is not used again: `Editor::own_id`. A map that is replaced leaves its folder as `custom<N>.bak1`. `terrain_height` reads their relief from a global grid: after changing `Land` by hand, call `publish_all`. The engine only replaces the whole list of meshes, so while editing the large meshes of other maps leave it (`workshop.rs::only_elsewhere`): never draw those on a made map.
- Bridges and piers of the made maps: `models/decks.rs` adds them to `terrain_height` only while the map is played (`World::lay_decks`), and `world::base_of` says at what height a model is placed. A new one is a row of `MODELS` and of `deck` in `models/studio_props.rs`. `sandbox/bridges_tour.txt` captures them (with `--maps sandbox/out/agent_maps`).
- Plants of the map editor: `models/plants.rs`; the trees have three levels (`foliage::detailed`). Rocks and street furniture come from `tools/studio-models/rocks.py` and `street.py`, through `models/studio_props.rs`. `sandbox/plants_tour.txt` captures them (same folder of maps).
- Saved changes point to objects by index. If a generator adds, removes or reorders objects, the game ignores the saved `move`, `delete` and `copy` entries of that map and says so.
- Interface: draw it with `ui.rs` (rounded panels, icons, text by its height), never with loose colors: they are LINEAR, and `ui::hex` converts the usual ones. Letters have different widths: measure with `ui::width` or `font::measure_width`, cut with `font::fit`. `menu main|open|graphics|close` opens the menus and `sandbox/ui_tour.txt` captures every screen.
- Player controls: [CONTROLS.md](CONTROLS.md). If a key changes, update it there.
- Vehicles are drawn with `chassis::draw`, never with `submit`: near the camera in PHOTOREAL it uses the body and the wheels that `chassis::of` gives. If a vehicle changes its size, change both models. The links of a track are a `Belt`. `sandbox/vehicles_tour.txt` captures them (with `--maps` and an empty folder).
- Vehicles in command mode (`V`): click selects, right click sends (or makes the soldiers board if it points at a vehicle), `Z` loads or unloads, `H` stops.
- Vehicles on OPEN SEA: `X` gets in or out, `Z` loads or unloads the squad, `W/S` moves forward, `A/D` turns, `Q/E` strafes, `Space` goes up and `Shift` goes down.
- Included scripts: `sandbox/gfx_tour.txt` (visual regression of both maps and modes), `sandbox/models_tour.txt`
  (soldiers, weapons and points of interest), `sandbox/bench.txt` (performance with 300 extra hostiles).
- `stats` also reports `tris` (triangles of the main and shadow passes).
- Memory: `stats` also prints the RAM of the process and what is on the GPU, by kind. `python sandbox/soak_maps.py EXE` changes maps for four rounds and fails if the memory grows more than 5 % (about 2 minutes). `textures bc7|rgba` changes the format of the material textures and `gpucull on|off` the culling on the GPU, both while running: compare formats inside one process, since two runs differ by more than what they gain. The compressed textures are kept in `cache/`, next to the executable; it can be deleted, and the next start makes them again.
- Recommended flow: touch shaders/meshes → `cargo build --release` → run the tour → look at the PNGs in `sandbox/out/` (ignored by git).
- `bench` separates `cpu_update_ms`, `cpu_render_submit_ms` and `swapchain_wait_ms` (GPU back-pressure): if the last one dominates, the bottleneck is the GPU.

## Rules for Models and Materials
- Front = +Z, up = +Y, anatomical right = -X. The real color is baked into the vertices: instance tints must be almost white.
- Paths are relative to `src/game/`. `mesh/optimize.rs`, the common shaders and the `MAT_*` constants belong to the engine. The properties of each mesh (LOD type, shadow, water) are declared in `models.rs::traits`.
- Pivots: `models/zombie.rs` and `models/xeno.rs` must match `anim_*.wgsl` (`models/beasts.rs` with `anim_beast.wgsl`); `models/soldier.rs` exports the measurements used by the IK in `soldier.rs`; the muzzles match `WeaponKind::muzzle_local`.
- `MAT_GLOW` marks self-lit vertices: it has no texture and goes out through the emissive path. `push_point_light` adds up to 12 lights per frame.
- `MAT_WATER` is the water surface (sea and river): it is blended at the end, over everything opaque. With `light_count.y = 1` (OPEN SEA) it is transparent: `submerge` tints each pixel with y < 0 according to the meters of water covering it. `MAT_SEABED` is the bottom and `MAT_RIPPLE` the wave texture.
- A new mesh gets automatic LOD and shadow levels (`mesh/optimize.rs`). The renderer chooses the level by projected error (`LOD_ERROR_PX`).
- Whatever never moves goes with `submit_static` (its shadow stays cached); the rest with `submit`. If the props of the world change, call `invalidate_static_shadows`.
- Marine, infected, stalker, barrel, crate, sandbags, brood pod and rock come from `assets/models/*.glb`. Edit them in
  `tools/models` (see its README), never by hand; `models/assets.rs` tests pivots, colliders and budgets.
  `--procedural-models` starts with the previous Rust builders for A/B captures and benchmarks.
- Marine and officer are Microsoft Rocketbox avatars (MIT, keep `assets/characters/LICENSE.md`) converted with `tools/characters/convert.py`. Regenerate them if the skeleton measurements change. Without BC support, or with `models procedural`, the procedural meshes are used.

## Engineering and Performance Principles ("Machine Language")
Every agent or developer working in this repo must respect these rules:
1. **Zero allocations (`malloc`/heap) in the hot loop**: never create new `Vec`, `String` or `HashMap` per frame; reuse preallocated buffers (`clear()` keeping capacity).
2. **Data-Oriented Design (SoA > AoS)**: for massive entities (zombies, particles, projectiles), prefer contiguous arrays friendly to **L1/L2 cache** and **SIMD (SSE4.2 / AVX2 / FMA)** auto-vectorization.
3. **Minimal CPU → GPU traffic**: pack vertices and instances into as few bytes as possible; use GPU instancing and avoid recomputing static matrices.
4. **Zero waste in shaders**: avoid unnecessary texture reads (e.g. early-out in PCF), avoid alpha blending on opaque geometry, minimize warp/wavefront divergence.
5. **Compatibility with toasters**: any advanced optimization (compute culling, indirect draw, AVX2) must keep clean compatibility with old integrated GPUs and safe fallbacks in `wgpu`.
6. **Measure before and after**: every optimization must show in real metrics (FPS, CPU frame time in ms, GPU draw calls, active instances, bytes uploaded per frame).

## Git Workflow and Atomic Commits
We work **strictly with local atomic commits**:
1. **One commit = one complete logical change that compiles**: never mix refactor, new feature and docs in the same commit.
2. **Mandatory validation before committing**:
   - Run `cargo check --all-targets` before each commit, and only the few tests of what changed.
   - **Long or heavy test suites always run in the GitHub cloud, never locally**: push the branch and open a pull request, and GitHub Actions (`.github/workflows/ci.yml`) runs them. Follow them with `gh pr checks N --watch`. Merge only when they pass. What needs a real GPU (captures and benchmarks of `sandbox/`) is not a test suite and stays local.
   - **Unstable tests are removed**: a test that sometimes passes and sometimes fails on the same code is deleted, not retried, ignored or given a wider limit. Prove it first by repeating it on `main` (30 runs or more): a test that always fails is a bug to fix, not an unstable test. Say in the commit how often it failed, and note in `PENDING.md` what is left without a test.
   - Committed code must always compile without errors.
3. **Message convention (Conventional Commits)**, in English:
   - `feat(scope): ...` — new functionality
   - `perf(scope): ...` — measurable performance optimization
   - `fix(scope): ...` — bug fix
   - `refactor(scope): ...` — restructuring without behavior change
   - `docs: ...` — documentation (`README.md`, `AGENTS.md`, plans)
   - `chore: ...` — build configuration, dependencies, gitignore
4. **Incremental progress**: when executing multi-step plans, each milestone or sub-optimization completed and verified must be recorded in its own atomic commit.
5. **Do not commit build artifacts**: `/target` and compiled binaries stay ignored in `.gitignore`.
6. **Preserve collaborator PRs and authorship (never clone/replace collaborator PRs)**: when reviewing or integrating work from a collaborator's PR (e.g. `lucasdiazcano`), **modify and push fixes directly onto their PR branch and merge their PR** instead of opening a separate clone PR that copies their code under another author. Only if multiple PRs strictly must be combined or selectively extracted, preserve their commits via `git cherry-pick` (keeping their original `Author`) and/or include `Co-Authored-By: <Name> <email>` — never erase their commit history or contributor attribution in `main`.
