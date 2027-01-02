# AI-First Map Editor & Blueprint-to-Map Generator Plan

> **Purpose**: Research synthesis (Lush Map Editor and modern procedural map editors) and AI-first architecture for rapid, non-destructive map authoring and **Sketch/Blueprint-to-Real-Map** generation in **Wiel RTS**.
> **Status**: Proposed plan (documentation only; no runtime changes yet).
> **Related docs**: [MAP_AGENT.md](MAP_AGENT.md), [03_MULTI_BIOME_BRUSH_EDITOR.md](vegetation/03_MULTI_BIOME_BRUSH_EDITOR.md), [WATER_RENDERING.md](WATER_RENDERING.md), [WILDLIFE_AND_SEARCH_PLAN.md](WILDLIFE_AND_SEARCH_PLAN.md).

---

## 1. Research Summary: Fast Modern Map Editors

### 1.1 Lush Map Editor (OlaHaldor)
Analyzed from public documentation and three reference videos:
- **Overview** (`https://www.youtube.com/watch?v=8Z75eZUmbYs`): Modern standalone map editor for large worlds (up to 8×8 km) replacing slow vertex-by-vertex workflows with fluid, high-level terrain, spline, and placeable tools.
- **Heightmap Stamps & Auto Texture** (`https://www.youtube.com/watch?v=yw9QD_x1OXE`):
  - Drag-and-drop **Heightmap Stamps** (mountains, ridges, valleys, craters, plateaus) with live scale, rotation, blend mode (`add`, `max`, `min`, `lerp`), and falloff.
  - **Auto Texture** rules driven by slope, altitude, and proximity to roads/water so creators never hand-paint rock cliffs or muddy banks.
  - Simultaneous terrain + foliage integration and instant **first-person walkthrough preview** inside the editor.
- **Spline Roads & Infrastructure** (`https://www.youtube.com/watch?v=dGJA7uT4uQw`):
  - Spline-based roads with configurable widths, curbs, sidewalks, barriers, **automatic junctions, roundabouts, and bridges**.
  - Drawing a road automatically flattens/grades the terrain underneath, clears/excludes conflicting foliage, and **auto-generates traffic and AI navigation splines** (plus optional real-world layout import such as OpenStreetMap / DEM via *Lush Map Visualiser*).
- **Creek / River Splines**: Dedicated water splines that carve realistic channel beds, slope banks, blend water surfaces, and drive wet/reed shoreline rules automatically.

### 1.2 Complementary Modern World-Building Paradigms
- **Non-Destructive Stamp Stacks (*MicroVerse*)**: Terrain stamps, lake carvers, and texture rules live in an ordered modifier stack rather than baking irreversibly into a heightmap, allowing instant rearrangement and undo.
- **Rule-Based Procedural Scatter (*Unreal Engine PCG*)**: Graphs/rules sample terrain height, slope, water distance, and spline proximity to scatter rocks, trees, micro-foliage, and roadside props organically without overlaps.
- **Path / Plot / Room Vector Authoring (*Canvas of Kings*)**: Users draw high-level paths (roads, walls, rivers) and regional plots (villages, farms, compounds); the generator fills plots with coherent buildings, fences, props, and trees using seeded controlled randomness.
- **Semantic Sketch-to-3D Painting**: Instead of placing individual meshes or sculpting every vertex, the author paints *semantic intent* (river, lake, forest, road, village, ridge, combat zone) on a 2D/3D canvas and lets deterministic rules + AI expand that blueprint into a playable 3D map.

---

## 2. Core Principle: AI-First by Construction

Every editor capability must be designed **AI-first**, meaning **human UI actions and AI agent calls execute the exact same declarative operations**:

1. **Single Declarative Source of Truth (`blueprint.json`)**:
   - Humans paint/drag in the editor; AI agents send JSON patches via `wiel_studio mcp` / `agent_link.rs` / `console.rs`. Both produce the same versioned **Blueprint IR** stored alongside `human_layer.json` and `agent_layer.json` in `maps/custom<N>/`.
2. **Semantic Intent Over Low-Level Coordinates**:
   - Agents (and humans) should be able to declare *"carve a 12 m river along this spline, cross it with a stone bridge on the main road, put a fortified hamlet on the east plot, and scatter pine forest on slopes >15°"* rather than manually emitting 400 individual `prop` coordinates.
3. **Deterministic Seeded Compilation + Full Undo**:
   - Compiling a blueprint with the same `seed` produces identical terrain, roads, water, buildings, and cover across runs and CI tests. Every compilation applies as a single atomic editor undo step (`Ctrl+Z`).
4. **Human Sovereignty (`human_layer.json` & `locked`)**:
   - Re-compiling a blueprint never overwrites manually locked human edits (`MAP_AGENT.md` ownership rules remain intact).
5. **Closed-Loop Visual & Playability Verification**:
   - Every generated map exposes structured spatial queries (`agent_link.rs`: height/water/nav/cover probes, top-down & angled `map_capture`, `agent search` semantic catalog) so an AI agent can inspect its own output, walk/test routes, and refine defects automatically.
6. **Open Multi-Backend Authoring (Never Locked to One Tool)**:
   - An AI agent is free to choose whatever authoring backend best fits the map — and mix them in the same project:
     - **Blueprint IR / Live Editor (`blueprint.json` + `agent_layer.json` + MCP)**: fastest for interactive maps, sketch-to-map workflows, and live co-editing while the author watches.
     - **Procedural Code & Scripts (Python / Rust / CLI)**: external scripts can procedurally generate `blueprint.json`, `agent_layer.json`, `heights.r16` / `paint.r8`, or import real-world DEM / OpenStreetMap data and hand them straight to the editor or headless runner.
     - **Blender & External 3D Tools (`.glb` / `tools/blender-lab` / `wiel_studio`)**: an agent can model bespoke terrain landmarks, bridges, interiors, or entire set-pieces in Blender (or via `wiel_studio sculpt` / neural sidecar), validate/repair them with `wiel_studio`, and inject them into the map's `models/` folder (`crafted.rs` / `agent model`) or embed them as static assets.
     - **Native Code Maps (`src/game/world/` + `src/game/models/`)**: when a map needs custom mission state machines, cinematics, or specialized mechanics beyond the custom-map format, the AI can author it directly in Rust.
   - All paths converge on the same verification loop (`map_audit`, headless `--script` captures, `F5` live playtest, and `TOASTER`/`PHOTOREAL` parity).

---

## 3. Blueprint-to-Real-Map Generator ("Draw -> AI Builds Real Map")

### 3.1 Authoring Input: Semantic Sketch Canvas (2D Top-Down + Live 3D Overlay)
The user can toggle a **Blueprint / Sketch Mode** (`Tab` or `BLUEPRINT` tab in the editor) to paint a fast schematic map over a blank or existing terrain, or import an external 2D sketch image (`blueprint.png` / SVG):

| Semantic Layer | Color / Brush | Parameters | Compiled Real-Map Output |
|---|---|---|---|
| **River / Creek** | Blue spline | `width_m`, `depth_m`, `bank_slope`, `water_palette`, `flow_speed` | Carves terrain channel, places stepped/sloped water bodies or river ribbon, applies wet/mud/sand auto-texture, scatters reeds/boulders, marks shallow ford crossings. |
| **Lake / Sea** | Cyan polygon | `elevation_y`, `depth_m`, `water_palette`, `shore_feather` | Excavates basin to target depth, creates local `water::Body` (or adjusts global sea), feathers shore foam/wetness. |
| **Roads & Bridges** | Gray spline | `road_class` (`dirt`, `street`, `highway`), `width_m`, `curbs`, `barriers` | Grades/flattens terrain along spline, paints asphalt/dirt surface, excludes vegetation, auto-inserts **bridges** where crossing river/lake splines, builds **junctions/roundabouts** at intersections, and generates **traffic + AI nav splines**. |
| **Elevation / Landforms** | Brown/White stamp or contour | `stamp_id` (`ridge`, `mesa`, `crater`, `hill`, `valley`, `cliff`), `height_m`, `radius_m`, `blend_mode`, `roughness` | Non-destructive heightmap stamp stack; drives cliff rock auto-texturing on steep slopes. |
| **Vegetation / Biomes** | Green/Olive/Amber polygon | `biome_preset` (see `03_MULTI_BIOME_BRUSH_EDITOR.md`), `density`, `edge_fade` | Populates multi-biome micro/macro vegetation respecting slope, altitude, water distance, and road/building exclusion masks. |
| **Buildings / Settlements** | Red/Orange plot polygon | `zone_type` (`hamlet`, `town_block`, `military_base`, `farm`, `industrial`, `ruins`), `density`, `seed` | Subdivides plots along adjacent road splines, levels ground pads, places enterable `World::town` buildings with interiors, fences, streetlights, parked vehicles, and courtyard cover. |
| **Tactical & Mission Pins** | Yellow/Purple markers | `pin_type` (`player_spawn`, `enemy_wave`, `objective`, `ambush`, `cover_line`, `directive`), `note` | Places squad spawns, wave entry points, sandbags/barricades, and attaches freeform text directives for the AI director. |

### 3.2 Two-Tier AI-First Compilation Pipeline

```mermaid
flowchart LR
    A["Human Sketch (2D/3D Canvas)<br/>or Imported PNG / Text Prompt"] --> B["Blueprint IR<br/>(blueprint.json)"]
    B --> C["Tier A: Deterministic Local Compiler<br/>(Rust, instant, offline)"]
    C --> D["Playable Real Map<br/>(Terrain, Water, Roads, Biomes, Buildings, Nav)"]
    B --> E["Tier B: Agentic AI Director<br/>(wiel_studio mcp + agent_link)"]
    D --> E
    E --> F["Visual & Tactical Critique<br/>(map_capture, nav/LOS checks, agent show)"]
    F -->|Refinement patch| D
```

1. **Tier A — Instant Deterministic Local Compiler (Rust, zero network/LLM dependency)**:
   - Runs locally inside `wiel-rts` in milliseconds–seconds when the user clicks `GENERATE MAP` (or runs `agent blueprint compile`).
   - Executes an ordered, non-destructive stack:
     1. Base height + **Heightmap Stamps** (`raise`/`lower`/`ridge`/`crater`/`mesa`).
     2. **Hydrology pass**: carve river/creek splines and lake basins; emit local `water::Body` entries.
     3. **Infrastructure pass**: grade road splines, resolve road-road junctions and road-water bridges, paint road surfaces, emit exclusion masks and vehicle/AI splines.
     4. **Auto-Texture pass**: paint ground materials automatically from slope (cliff rock), altitude (snow/alpine), water proximity (mud/sand/wet shore), and biome masks.
     5. **Settlement & Plot pass**: align enterable buildings (`World::town` prefabs) to road tangents inside building plots, level pads, add yards/fences/props.
     6. **Biome Vegetation pass**: run deterministic scatter (`03_MULTI_BIOME_BRUSH_EDITOR.md`) outside road/water/building exclusion masks.
     7. **Tactical Cover & Nav pass**: place cover along chokepoints/bridges/plazas and rebuild `Nav` + traffic lanes.
2. **Tier B — Agentic AI Director (MCP / Vision-Language Agent)**:
   - Reads `blueprint.json`, any pinned natural-language `directive` notes, and (when a user imports a hand-drawn image) converts a sketch PNG into `blueprint.json` semantic layers.
   - Orchestrates live, watchable construction (`agent show` per phase: terrain -> water -> roads -> buildings -> cover -> units -> lighting/weather) using `agent search` (`catalog_search.rs`) and `map_make_model` for bespoke landmarks.
   - Audits the compiled result via `map_capture` (top-down + ground-level shots) and automated checks (no floating buildings, bridges connect both banks, valid nav paths from spawns to objectives, balanced sightlines/cover) before handing off to `F5` first-person playtesting.

---

## 4. AI-First Schema & Tooling Extensions (`mapfile/` + `agent_link.rs` + `wiel_studio mcp`)

Extend the existing `agent_layer.json` / MCP surface rather than inventing a parallel protocol:

- **New Blueprint & High-Level Operations (`src/game/mapfile/schema.rs`)**:
  - `height_stamp`: `{ id, stamp, pos, radius, height, yaw_deg, blend, seed }`
  - `river_spline`: `{ id, path, width, depth, water_palette, bank_slope, ford_at }`
  - `road_spline`: `{ id, path, width, road_class, curbs, barriers, auto_bridge, auto_nav }`
  - `auto_texture`: `{ id, rules: [{ surface, slope_min_deg, slope_max_deg, alt_min, alt_max, water_dist_max }] }`
  - `zone_plot`: `{ id, polygon, zone_type, density, orient_to_road, seed, directive }`
  - `biome_zone`: `{ id, polygon, biome_preset, density, seed }`
- **New MCP / HTTP / Console Endpoints (`agent_link.rs`, `console.rs`, `wiel_studio mcp`)**:
  - `map_get_blueprint` / `map_set_blueprint` — read/write `blueprint.json` layers.
  - `map_compile_blueprint` — run Tier A deterministic compiler (full or single dirty region) with structured report (bridges built, buildings placed, skipped/blocked counts, nav connectivity).
  - `map_audit` — machine-readable playability report (floating props, blocked doors, disconnected nav islands, bridge bank gaps, line-of-sight choke metrics) so AI agents can self-correct without guessing.
  - `map_import_sketch` — register a 2D semantic sketch image (`blueprint.png`) and color legend for AI-assisted vectorization into `blueprint.json`.

---

## 5. Boundary Between `wiel-engine` and `wiel-rts`

| Layer | Repository | Responsibility |
|---|---|---|
| Single-mesh terrain vertex/chunk upload (`update_terrain_chunk`) | `wiel-engine` | Fast interactive stamp/spline sculpting without rebuilding all world meshes |
| Road/river spline mesh ribbon builder (optional generic helper) | `wiel-engine` | Reusable strip mesh generation with UVs and terrain conforming |
| Blueprint IR, sketch canvas UI, auto-texture rules, building plot solver, bridge/junction placement, nav/traffic spline export, `map_audit`, MCP tools | `wiel-rts` | Game-specific map format, `World::town` buildings, `catalog_search.rs`, tactical cover, and `agent_link.rs` |

Performance & world-rules constraints:
- All Blueprint/editor/AI-generated buildings and large maps must follow [WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md](WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md): destructible panels + structural collapse (including tank/heavy-vehicle breaching), playable interiors, indoor/outdoor portal culling, progressive LOD/impostors + draw distance, sequential chunk streaming for large maps, universal explosion craters, and `physics: off | light | full` support.
- Keep live gameplay hot loops at `game_p50 == 0` heap allocations (blueprint compilation runs only in editor mode or map load).
- Respect `TOASTER` and `PHOTOREAL` parity; cap macro prop counts and expose per-chunk triangle/instance budgets directly in the editor UI and `map_audit` output.

---

## 6. Phased Implementation Roadmap

1. **Phase 0 — Blueprint IR & Audit Foundation**:
   - Define `blueprint.json` schema in `src/game/mapfile/blueprint.rs`, expose `map_get_blueprint` / `map_set_blueprint` / `map_audit` in `agent_link.rs` + `console.rs`, and wire deterministic undo snapshots.
2. **Phase 1 — Heightmap Stamps & Auto-Texture Rules (Lush-inspired)**:
   - Built-in procedural + heightmap stamp library (hill, ridge, valley, mesa, crater, cliff) with live preview gizmo and non-destructive stack.
   - Slope/altitude/water-proximity Auto-Texture pass driving `Ground` materials (`MAT_SNOW`, `MAT_ICE`, `MAT_SAND`, `MAT_ASPHALT`, rock, mud, grass).
3. **Phase 2 — Spline Roads, Bridges & River/Creek Carving**:
   - `road_spline` (terrain grading, intersections/junctions, automatic bridge spans over water, foliage exclusion, traffic + AI nav spline generation).
   - `river_spline` (channel carving, stepped/sloped water bodies, wet/reed banks, ford crossings).
4. **Phase 3 — Interactive Sketch Canvas & Deterministic Blueprint Compiler (Tier A)**:
   - Top-down 2D/3D **Blueprint Sketch Mode** in the editor (paint rivers, lakes, roads, vegetation biomes, building plots, elevation stamps, and tactical pins).
   - One-click `GENERATE MAP` (`Tier A` compiler) converting the painted schematic into a complete playable 3D map with enterable `World::town` buildings, roads, bridges, water, and biomes, plus instant `F5` first-person test.
5. **Phase 4 — Agentic Sketch-to-Map Director (Tier B, AI-First)**:
   - Image-sketch import (`blueprint.png` -> semantic layers) + pinned natural-language zone directives.
   - Full closed-loop `wiel_studio mcp` workflow: agent interprets sketch + directives, compiles Tier A base, enriches details/cover/units/waves/lighting step-by-step with `agent show`, runs `map_audit` + `map_capture`, and fixes issues automatically.
