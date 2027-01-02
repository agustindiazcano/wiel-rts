# Procedural Wildlife, Editor Animals & Semantic Search Index Plan

> **Scope**: Toggleable procedural insects, critters, and birds (with future killable combat support), placeable animal units in the map editor, and a unified JSON/dictionary keyword search index for both the editor UI and AI agents.

---

## 1. Current Baseline Audit

- **Editor Units (`src/game/custom.rs::KINDS`, `src/game/editor/panel.rs`)**: 130 entries across 8 groups, containing **zero peaceful/Earth animals** (only hostile sci-fi/prehistoric `CREATURES`: Raptor, Rex, Squid, Xeno, Scarab, Mantis, Worm, Tyrant, Queen).
- **Isolated Animals in Game Code**:
  - `src/game/amoeba.rs::WildlifeKind`: `Fish`, `Frog`, `Insect`, `Plant`, `Dog`, `Cow` (restricted to `MapId::Amoeba`).
  - `src/game/fauna.rs`: procedural alien `Drifter`, `Skimmer`, `Crawler` (restricted to `MapId::HiveWorld`).
  - `src/game/devonian.rs`: prehistoric reef fish/ammonoids/trilobites (restricted to `MapId::Devonian`).
  - `src/game/model_showcase.rs`: `brown_horse` `.glb` (showcase only).
- **Editor & Agent Search (`panel.rs::lay_found`, `agent_link.rs::assets`)**:
  - UI search only checks `label.contains(self.search)` inside the **active tab** (no cross-tab search, no tags, no synonyms).
  - `agent_link::assets()` returns flat lists without semantic keywords or a search query endpoint.

---

## 2. Procedural Ambient Wildlife (Insects, Critters & Birds)

### 2.1 Species Roster & Habitat Matrix

| Tier | Species | Habitats | Movement & Behavior | Killable (Phase 2) |
| --- | --- | --- | --- | --- |
| **Micro-Insects** | Cockroaches, Beetles | Urban, Concrete, Indoors, Ruins, Sewers | Fast wall/floor skittering, scatter away from flashlights & footsteps | Yes (stomp / bullet / fire) |
| **Flying Insects** | Butterflies, Moths, Fireflies | Grass, Forest, Meadow, Night lamps | Fluttering spline wander; moths/fireflies orbit lamps at night | Yes (swat / blast) |
| **Small Ground Critters** | Rats, Squirrels, Rabbits, Frogs | Rats: Urban/Ruins; Squirrels: Forest/Trees; Frogs: Lake shores | Dart between cover/trees; flee gunshots & approaching units | Yes (single shot, small ragdoll/poof) |
| **Birds** | Crows, Pigeons, Seagulls, Songbirds, Hawks | Crows/Pigeons: Town/City; Seagulls: Coast/Harbor; Hawks: Mountains | Perched → startled flock takeoff on gunshots → circling boids → re-perch | Yes (shot out of sky, falling feathers) |

### 2.2 Controls & Toggleability
- **Global Setting (`graphics.rs`)**: `WILDLIFE` (`OFF`, `LOW`, `MEDIUM`, `HIGH`) so low-end PCs (`TOASTER`) can disable ambient wildlife with zero CPU/GPU cost.
- **Per-Map / Editor Controls (`custom.rs`, `dials.rs`, `editor/panel.rs`)**:
  - New group `WILDLIFE` in `RULES` or `TERRAIN`:
    - `Set::WildlifeMode`: `AUTO (BY BIOME)`, `OFF`, `CUSTOM`.
    - Sliders (when `CUSTOM` or overriding): `Insects` (0–100%), `Critters` (0–100%), `Birds` (0–100%).
    - `Set::WildlifeKillable`: `ON` / `OFF` (Phase 2 toggle for shooting/killing ambient animals).
- **Architecture**:
  - **`wiel-engine`**: lightweight instanced wing-flap / skitter vertex animation (`anim_critter`) + distance culling.
  - **`wiel-rts` (`src/game/wildlife.rs`)**: fixed-cap zero-alloc SoA pools (e.g., 128 insects, 64 critters, 64 birds) seeded deterministically from map seed, recycled around the camera within a 90 m bubble. Reacts to `senses.rs` gunshot noises (startling flocks of crows!).
  - **Phase 2 Killable**: raycast hit-check against critter/bird bounding spheres during weapon fire / explosions → transitions state to `Dead`, plays feather/dust burst, optionally leaves small carcass or triggers `amoeba`/predator interest.

---

## 3. Placeable Animal Units in the Map Editor

- Add a new `UNITS -> ANIMALS` group in `src/game/editor/panel.rs` and corresponding `What::Animal(AnimalKind)` entries in `src/game/custom.rs::KINDS`:
  - **Domestic / Farm**: `dog`, `cow`, `horse`, `sheep`, `chicken`
  - **Wild / Forest**: `deer`, `wolf`, `bear`, `squirrel`, `rat`, `frog`
  - **Birds**: `crow`, `seagull`, `hawk`
  - **Aquatic**: `fish_school`, `shark` (for deep water)
  - **Alien (from Hive World)**: `drifter`, `skimmer`, `crawler`
- Each placed animal supports `owner` (`Nature` / `Neutral` by default, or `Player`/`Enemy` for guard dogs/wolves), `hp`, and waypoint/roam radius in `human_layer.json`.

---

## 4. Semantic Keyword Search Index & Agent Dictionary

### 4.1 Unified Search Schema (`CatalogEntry`)
Every placeable item across `KINDS` (units, animals, vehicles, buildings, lights, items) and `palette::all()` (props, trees, rocks, furniture, crafted models) gets a static metadata record, exported as JSON for tools/agents and queried live by the editor UI:

```json
{
  "id": "crow",
  "kind": "unit",
  "tab": "units",
  "group": "ANIMALS",
  "label": "CROW",
  "keywords": ["bird", "raven", "flying", "animal", "wildlife", "black", "flock", "ave", "cuervo"],
  "tags": ["animal", "flying", "ambient", "killable"],
  "footprint_m": [0.4, 0.4]
}
```

### 4.2 Editor UI Search Improvements (`src/game/editor/panel.rs`)
- **Cross-Tab Search**: typing in `SEARCH...` matches against `label`, `name`, `group`, AND `keywords` across **both `OBJECTS` and `UNITS`** (showing a small badge `[UNIT]` / `[OBJ]` / `[ANIMAL]`), with relevance ranking (exact prefix > label match > keyword match).
- **Filter Chips**: quick filter buttons (`ALL`, `UNITS`, `ANIMALS`, `VEHICLES`, `BUILDINGS`, `LIGHTS`, `NATURE`).

### 4.3 AI Agent Control (`src/game/agent_link.rs` + `wiel_studio mcp`)
- Add `agent search <query>` (console) and `POST /search` / `map_search_assets` (JSON protocol / MCP):
  - Accepts `{ "query": "dog", "tags": ["animal"], "limit": 20 }`.
  - Returns ranked matching entries with exact `id`, `placement_type` (`unit` vs `prefab`), `size`, and valid parameters so an AI agent never has to guess internal IDs or scan 400+ raw items!
- Export the full dictionary on demand via `wiel_rts --dump-catalog <path.json>` so external scripts and agents can index it offline.

---

## 5. Sequenced Rollout

1. **Phase 1 (Search Dictionary)**: Add keyword metadata to `KINDS` and `palette.rs`, enable cross-tab keyword search in `editor/panel.rs`, and add `map_search_assets` to `agent_link.rs`.
2. **Phase 2 (Placeable Editor Animals)**: Wire existing `Dog`, `Cow`, `Horse`, `Fish`, `Frog`, `Drifter`, `Skimmer`, `Crawler` into `UNITS -> ANIMALS` with roam/flee AI and save/load tests.
3. **Phase 3 (Procedural Insects, Critters & Birds)**: Implement `src/game/wildlife.rs` SoA pools with biome rules, editor density dials, gunshot startle, and `WILDLIFE` graphics toggle.
4. **Phase 4 (Killable Wildlife)**: Add ballistic/blast hit checks, falling-bird physics, and `Set::WildlifeKillable` toggle.
