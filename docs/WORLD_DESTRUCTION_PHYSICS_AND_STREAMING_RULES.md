# Universal World Rules: Destructible Buildings, Interiors, Craters, Global Physics & Streaming Performance

> **Purpose**: Canonical design and performance contract for **Wiel RTS** (and supporting primitives in **Wiel Engine**). Every new map, building, editor blueprint, and gameplay system must follow these rules.
> **Status**: Active design standard & roadmap (documentation only; individual subsystems roll out incrementally with measured CI and UHD 620 budgets).
> **Related docs**: [GAMEPLAY_SYSTEMS_PLAN.md](GAMEPLAY_SYSTEMS_PLAN.md), [ATMOSPHERE_AND_CULLING_PLAN.md](ATMOSPHERE_AND_CULLING_PLAN.md), [AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md](AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md), [PERFORMANCE_ARCHITECTURE.md](PERFORMANCE_ARCHITECTURE.md), [MEMORY_AND_VRAM_PLAN.md](MEMORY_AND_VRAM_PLAN.md).

---

## 1. Universal Destructible Buildings & Structural Collapse

**Rule**: **All buildings across all maps** — including `TOWN`, `SNOW TOWN`, `HOSPITAL SIEGE`, `RED MESA`, `OMAHA BEACH`, `BIG CITY`, custom editor maps, Blueprint-generated settlements, and future maps — must be **destructible by default**, not static indestructible boxes.

### 1.1 Panel-Level Destruction & Support-Graph Collapse
- **Modular panels**: Exterior walls, interior partitions, windows, doors, floor slabs, stairs, and roofs are subdivided into discrete structural panels (`Piece` / `models/town/panels.rs`) with material (`Wood`, `Brick`, `Concrete`, `Metal`, `Glass`) and HP.
- **Structural collapse (`struts.rs` / `csrc/phys/struct_graph.h`)**: Every destructible building tracks load-bearing connectivity to the ground. Destroying load-bearing walls or columns triggers a fast C17 BFS collapse of unsupported upper floors/roofs into falling rigid debris chunks (`debris.rs`) that crush units underneath and settle into climbable rubble piles (`Holder::LowWall`).
- **Tactical coupling**: Breaking a panel or collapsing a building immediately updates:
  - `Bvh4` `active_mask` (line of fire, line of sight, collision),
  - `cover.rs` (high cover downgrades to low cover or rubble; windows/breaches become firing positions),
  - `nav.rs` / `nav/floors.rs` (units breach through holes; lost floors/stairs drop units above),
  - **Indoor portal culling** (see Section 3.1: every broken wall panel opens a live visibility portal).
- **Large high-rises (`BIG CITY`)**: Multi-storey towers follow the same rule using **chunked/floor-band structural graphs** — street-level facades, lobbies, and individual floor bands breach and collapse locally, while catastrophic loss of ground-floor columns triggers a staged top-down pancake/tilt collapse into a rubble mound without blowing the frame or VRAM budget.

### 1.2 Tank & Heavy-Vehicle Kinetic Breaching
- **Momentum-driven wall breaching**: When a moving vehicle hits a building wall, door, fence, or pillar, structural damage scales with kinetic momentum (`mass * speed`) and vehicle armor class (`vehicles/wheels.rs`, `GAMEPLAY_SYSTEMS_PLAN.md` Sec. 9):
  - **Battle Tanks (60 t), Medium Tanks (30 t), Bulldozers, APCs (18 t)**: plow straight through wood fences, wooden walls, and brick walls at moderate speed; crack and breach reinforced concrete walls on sustained ramming; shearing load-bearing corners/columns triggers real **structural collapse** around or behind the tank.
  - **Heavy Trucks / Buses (9–13 t)**: smash through wood walls, storefronts, glass, and light brick, taking front/engine damage and losing speed.
  - **Cars / Motorcycles (0.2–2.2 t)**: shatter glass and wooden fences/doors, dent and stop against brick/concrete walls (transferring crash impulse to occupants).
- Crashing aircraft (`GAMEPLAY_SYSTEMS_PLAN.md` Sec. 11) apply the same kinetic breach rule along their slide path.

---

## 2. Universal Enterable Interiors

**Rule**: **Every building must have a playable interior** (rooms, floors, stairs/lifts, doors, windows, and furniture/props) rather than being a hollow facade.

- **On-demand / seeded interiors**:
  - Small/medium maps (`TOWN`, `SNOW TOWN`, `HOSPITAL SIEGE`, custom/blueprint maps) instantiate `World::town` plans with full multi-floor interiors and navigation (`nav/floors.rs`).
  - Large urban maps (`BIG CITY` and large Blueprint cities) generate or stream interiors **on demand from a deterministic seed** (`world/bigcity/inside.rs`, `models/rooms/`) only when the player, squad, or camera is within activation range, keeping idle memory and draw calls bounded.
- **Interior gameplay parity**: Doors open/weld/break by material (wood splinters, metal knocks off hinges whole, glass shatters), furniture breaks or burns, and indoor acoustics/senses (`HOLLOW STATION` closed-room senses) apply uniformly.

---

## 3. Strict Performance, Portal Culling, Impostors & Draw-Distance Rules

High destructibility and full interiors are only viable on low-end GPUs (Intel UHD 620 / `TOASTER`–`LOW`) if rendering obeys strict visibility and distance rules:

### 3.1 Indoor / Outdoor Portal Culling
- **When the camera is INSIDE a building**:
  - **Do NOT render the exterior world by default.**
  - Collect active **open portals** on the current room/floor: transparent/broken **windows**, open **doors**, and **breached/collapsed wall panels** (linked to `ATMOSPHERE_AND_CULLING_PLAN.md` broken-panel portal culling).
  - Project those portals to screen-space scissor/frustum bounds. **Only exterior objects/terrain visible through those portals are submitted and drawn.** If the player faces a solid interior wall with no portals in view, exterior draw cost drops to zero.
- **When the camera is OUTSIDE a building**:
  - **Do NOT draw interior rooms, stairs, or furniture** unless the building is within close detail range AND visible through an open door, window, or breached wall (or the player is in command view with roof cutaway enabled).
  - Distant windows use cheap interior-mapped panes (`models/panes.rs`) instead of real interior geometry.

### 3.2 Distance-Based LOD, Impostors & Progressive Detail Loading
Every map object class must follow a progressive distance ladder scaled by the active **Draw Distance** setting (`TOASTER`, `LOW`, `MEDIUM`, `HIGH`, `ULTRA`, `OVERDRIVE`):

| Distance Band | Buildings | Foliage & Props | Physics & AI |
|---|---|---|---|
| **Near** (`0 – 70 m`) | Full enterable mesh + modular destructible panels + interiors (if visible via portals) | Full PBR mesh, grass collision, wind, interactive physics | Full `PHYSICS LAB` solver active (inside wake bubble), full AI |
| **Mid** (`70 – 220 m`) | Merged single-mesh exterior shell (`town far`), no interior meshes, baked/simplified windows | Low-poly LOD mesh, no micro-props | Sleeping rigid bodies, coarse AI LOD (`> 45 m`) |
| **Far** (`220 m – Draw Distance`) | Ultra-simple silhouette / block proxy | **RAM-cached Octahedral Impostors** (`wiel-engine` `impostors.rs`) | Unloaded / dormant |
| **Beyond Draw Distance** | Culled (hidden smoothly by atmospheric/aerial fog) | Culled | Dormant (only macro simulation state if needed) |

- **Progressive loading on approach**: High-detail meshes, interiors, destructible panel buffers, furniture, and local lights load/activate smoothly as the player approaches and release/sleep as the player moves away.

### 3.3 Sequential / Incremental Streaming for Large Maps
Large worlds (`BIG CITY` 2×2 km, `AIRFIELD RANGE` 2.6×2.6 km, large custom/Blueprint maps) must stream **sequentially and incrementally** as the player moves:
- **Spatial chunk/block grid**: Partition terrain, buildings, props, vegetation, and road networks into fixed spatial blocks (e.g., `64×64 m` or `128×128 m` chunks).
- **Per-frame streaming budget**: Never stall the main thread loading an entire neighborhood at once. Load a bounded number of chunks/pieces per frame ordered by a **camera-view priority queue** (front-of-camera + predicted movement direction first, using the preallocated fresh-view queue validated in `PERFORMANCE_ARCHITECTURE.md` P2).
- **Amortized GPU & shadow updates**: Dirty static shadow maps and single-mesh terrain/building vertex buffers upload incrementally without causing >16 ms frame hitches.
- **Resident memory cap**: Unload or demote distant behind-camera blocks to impostors/shells once past the eviction hysteresis radius so RAM and VRAM stay flat during continuous travel across the map.
- **Zero hot-loop heap allocations**: Streaming queues, scratch buffers, and cull lists are preallocated (`game_p50 == 0`).

---

## 4. Universal Explosion Craters on All Maps

**Rule**: Explosions and heavy impacts must be able to **deform the ground and create real craters on EVERY map** (`soil.rs`, `models/craters.rs`, `models/relief.rs`), not only on `SNOW TOWN`, `EARTH OUTPOST`, and `ANTARCTICA`.

- **Material-scaled crater depth**:
  - **Soil / Grass / Mud / Sand / Snow**: deep physical bowl with raised rim (`Holder::Crater` cover), disturbed texture/scorch decal, and water pooling when dug below the local water table.
  - **Ice**: cracks, shatters into floating plates, and opens freezing water holes (`models/ice.rs`).
  - **Concrete / Asphalt / Rock**: shallow chipped crater + blast scorch + physical rubble chunks.
- **Gameplay & AI integration**: `terrain_height` reflects crater depth for feet, wheels, tracks, and ragdolls; `cover.rs` registers crater rims as crouch/prone cover; `nav.rs` updates traversability/cost.
- **Performance cap**: Bounded circular crater pool per map (oldest/shallowest craters recycled or flattened first), rendered before underlying coarse ground with single-mesh chunk updates in `wiel-engine` so crater cost stays under `< 2.5 ms` (`< 1.0 ms` with coarse LOD) on UHD 620.

---

## 5. Universal `PHYSICS LAB` Physics Across All Maps

**Rule**: Every systemic physics capability validated in `PHYSICS LAB` must work consistently across **all maps** — not remain trapped inside the lab.

- **Unified systemic features**:
  - C17 XPBD ragdolls (living knockdowns, death impulses, sleeping/waking on touch/blast/floor-loss),
  - Rigid-body debris, Half-Life-style object grabbing, charged throws, and climbable prop stacks (`haul.rs`),
  - Mass-based vehicle crashes, crushing, rollovers, and tank wall breaching,
  - Modular building destruction, floor weight breakthrough, and structural collapse (`struts.rs`),
  - Material-based doors (wood splinters, metal falls whole), bendable/breakable fences, and falling trees/lampposts (`world/fall.rs`),
  - Ground surface traction/sinking (`harm.rs`), universal swimming/buoyancy, and wind-driven fire propagation (`world/town/fire.rs`).
- **Per-map / settings tier (`physics: off | light | full`)**:
  - **`full`** (default when `c-kernels` is active): all systemic physics enabled inside the active **proximity wake bubble** around the player, camera, and recent combat/explosions; everything outside sleeps at zero CPU cost.
  - **`light`** (fallback for very low-end CPUs or without `c-kernels`): ragdolls, loose objects, craters, and simplified panel destruction with tighter active body/debris caps.
  - **`off`**: legacy kinematic/static mode for deterministic comparison or extreme potato hardware.

---

## 6. Engine vs. Game Responsibilities

| Capability | `wiel-engine` | `wiel-rts` |
|---|---|---|
| Single-mesh terrain/building vertex & chunk upload | Yes (`update_mesh_slice` / chunk upload) | Supplies dirty crater & breached-building geometry |
| Portal frustum/scissor occlusion & Hi-Z / HiZ-CPU culling | Yes (generic portal/occlusion queries) | Computes indoor room portals from windows, doors & broken panels |
| Octahedral impostors & LOD infrastructure | Yes (`impostors.rs`) | Registers map assets, distance bands & `town far` shells |
| C17 `wiel_physics` solver, `Bvh4`, `struts`, `ragdoll` | Yes (`crates/wiel_physics`) | Wires wake bubbles, tank breaching, craters, interiors, cover & `Nav` |

---

## 7. Phased Rollout Checklist

1. **Universal Craters (`soil.rs`)**: Enable crater pool + material depth table on all remaining maps (beyond `SNOW TOWN`, `EARTH OUTPOST`, `ANTARCTICA`).
2. **Tank & Heavy-Vehicle Wall Breaching**: Wire kinetic momentum threshold (`mass * speed` vs panel material HP) in `vehicles/wheels.rs` -> `world/town/breach.rs` -> `struts.rs` collapse; verify tank driving through a house in `PHYSICS LAB` and `SNOW TOWN` / `TOWN`.
3. **Indoor/Outdoor Portal Culling**: Implement room portal list (windows + open doors + breached wall panels) to cull exterior draws when indoors and interior draws when outdoors; measure UHD 620 frame-time savings in `TOWN` and `BIG CITY`.
4. **Universal `physics: off | light | full` Switch & Wake Bubbles**: Expose setting globally, roll out `full` physics from `TOWN` (`townphysics`) -> `HOSPITAL SIEGE` -> `RED MESA` -> `OMAHA BEACH` -> `FORTRESS ISLAND` -> `BIG CITY` -> custom/Blueprint maps.
5. **Sequential Large-Map Streaming & Impostor Tiers**: Unify `BIG CITY` / `AIRFIELD RANGE` / large custom maps under a single bounded chunk streamer with resident memory caps, progressive interior loading, and configurable draw distance.
6. **Universal Destructible Interiors in `BIG CITY` & Blueprint Maps**: Extend panel destruction + staged floor-band collapse to `BIG CITY` buildings and require all new editor/Blueprint/AI-generated buildings to use destructible enterable plans by default.
