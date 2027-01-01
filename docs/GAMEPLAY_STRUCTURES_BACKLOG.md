# Gameplay expansion backlog — buildings, infrastructure and locations

Date: 2027-01-01 | Baseline: `main@fb1f08c4a285778754e07a11611cfd1ffc300084`.

All IDs are **Proposed**. Priorities and S/M/L difficulty are estimates, not measured commitments. See [vehicles and equipment](GAMEPLAY_COMBAT_BACKLOG.md).

## Existing building systems (avoid duplication)

- `build.rs`: 16 existing roles, including wall, gate, watchtower, four turret types, floodlight, mine, bunker, barracks, armory, infirmary and generator/reactor. The generator accelerates turrets; it is not a general wiring simulation.
- `world/built.rs`: enterable constructed rooms, colliders and furniture; room types already include Lab and Home.
- `models/town.rs` and `world/town.rs`: plan-driven shells, interiors, openings, floors, stairs and town damage/fire. Existing types include houses, apartments, market, police, hospitals, gas station, church, barn and factory.
- `models/civic.rs` and `world/bigcity/`: existing mall, police/hospital, military base and city districts; port already contains warehouse and gantry assets.
- `custom.rs`: editor catalog uses stable names and distinguishes `What::Structure` (runtime build role) from `What::Building` (town-style placeable building). Do not conflate these.
- `world/hollow.rs`, `world/vault.rs`: scripted room plans, gates and lighting; reuse their concepts without assuming a generic underground generator exists.

## A. Functional structures (constructible base features)

| ID | Building | Priority | Size | Playable MVP / reuse |
|---|---|---|---|---|
| B01 | Vehicle workshop / repair bay | P1 | S–M | Park in marked bay; repair with resources or engineer, reuse vehicle repair and build rooms |
| B02 | Fuel and supply depot | P1 | S–M | Refill parked vehicle or collect a limited supply; reuse inventory/jerry cans; separate from armory |
| B03 | Operations / communications room | P1 | M | Display known objectives and issue one support or extraction order; no global radar rewrite |
| B04 | Drone service station | P1 | M | Recharge/recall one scouting drone (V02/W05); reuse service interface |
| B05 | Vehicle shelter / hangar | P2 | M | Boardable vehicle in covered bay with gate; no automatic production in MVP |
| B06 | Sensor mast upgrade | P2 | S–M | Add a non-perfect motion/visibility mode to existing tower instead of duplicating it |
| B07 | Quarantine / decontamination module | P2 | M | Treat or isolate existing contamination status; timed interaction, reuse infirmary concepts |
| B08 | Water pumping / filtration station | P2 | M | Interactive valve and one local water objective; no general fluid network |
| B09 | Armored airlock/checkpoint | P1 | M | Two doors with visible state; reuse gates/rooms; mechanical safety interlock as game puzzle |
| B10 | Emergency power relay | P2 | M | One generator powers one named group of lights/doors; failure and restoration; no full grid yet |
| B11 | Landing pad / extraction marker | P1 | S–M | Mark an existing aircraft landing zone; trigger rescue/load/extract objective |
| B12 | Field research lab | P2 | M | Sample pickup and analysis objective; reuse RoomKind::Lab and inventory |
| B13 | Observation post / periscope station | P2 | S–M | Player camera from protected vantage; distinct from automated watchtower |
| B14 | Modular bridge / temporary crossing | P3 | L | Fixed prefab crossing first; test water, nav, collapse and clearance separately |

## B. New placeable building types and environments

| ID | Building | Priority | Size | Gameplay identity / suggested map |
|---|---|---|---|---|
| C01 | Multi-storey parking garage | P1 | M | Ramps, columns, roof and vehicle access; BIG CITY / TOWN |
| C02 | Logistics distribution center | P1 | M | Loading docks, shelves, forklift prop, office mezzanine; distinct from existing exterior warehouse |
| C03 | Subway entrance and station | P2 | L | Start with one stair, platform and service room; TOWN/BIG CITY; tunnels/network deferred |
| C04 | Underground stormwater / maintenance chamber | P2 | M–L | One self-contained room and access stair, pipes and local water; no citywide sewer |
| C05 | Shopping arcade / small commercial block | P2 | M | Individual enterable shops and shutters, not a duplicate of BIG CITY mall |
| C06 | School / university wing | P2 | M | Classrooms, corridors, assembly hall; evacuation/exploration scenario only |
| C07 | Industrial power substation / control room | P1 | M | Switchboard, fenced yard, lights and service objective; RED MESA/TOWN |
| C08 | Railway depot and terminal | P2 | M–L | Static platforms, sheds and carriages; moving trains a separate milestone |
| C09 | Dam control house / spillway station | P3 | L | Small reservoir, valves and catwalk; existing water renderer is not dam-flow simulation |
| C10 | Mountain cable-car station | P3 | L | Static station and observation area first; cable motion deferred |
| C11 | Container terminal interior | P2 | M | Expand existing port assets with accessible offices, storage aisles and inspection rooms |
| C12 | Greenhouse / hydroponic habitat | P1 | M | Glass panels, grow lights, plant rows and climate objective; TERRAFORMATION |
| C13 | Orbital cargo / maintenance hangar | P2 | M | Original modular walkable bays, shutters, service consoles; HIVE WORLD / sci-fi custom map |
| C14 | Deep research containment wing | P1 | M | Observation windows, airlock and an emergency-state objective; HOLLOW STATION-style original location |
| C15 | Arctic weather station | P2 | M | Heated rooms, antenna and snow vehicle garage; ANTARCTICA |
| C16 | Coastal lifeboat and dive station | P2 | M | Boat access, equipment room, survey launch; OPEN SEA/DEVONIAN-inspired noncombat exploration |
| C17 | Hotel / office floor variant | P2 | M | Repeatable rooms with halls, stairs and a service core; existing plans and furniture first |
| C18 | Observatory / radar dome | P2 | M | Walkable control room and optional rotating exterior prop; atmospheric/night survey |

## C. Environment interactions and mission loops

| ID | Concept | Priority | Size | Minimum scope |
|---|---|---|---|---|
| E01 | Local power failure and emergency lights | P1 | M | One authored circuit, clear state, manual restore; HOLLOW STATION and custom test |
| E02 | Operable blast doors and security shutters | P1 | M | Closed/open/jammed, collision and nav update; existing doors/gates |
| E03 | CCTV terminal and remote cameras | P1 | M | Switch between two fixed cameras; show loss of view/power |
| E04 | Search-and-rescue / evacuation | P1 | M | Find a friendly, escort/load to extraction; reuse wounded and vehicle transport |
| E05 | Industrial moving platform / goods lift | P2 | M–L | One bounded vertical route with passenger safety; test floor/nav integration |
| E06 | Local water rise and drainage event | P2 | M–L | Authored water elevation transition only if body updates are supported; validate swimmers and boats |
| E07 | Functional fire station / equipment lockers | P2 | M | Reuse extinguishers and fire; playable utility services rather than new fire solver |
| E08 | Procedural modular interiors (limited) | P2 | M–L | Deterministic kit of valid halls, rooms, entrances and service panels; validate connectivity; no arbitrary infinite city interiors |
| E09 | Hazard signs, alarm and PA states | P2 | S–M | Reuse audio/UI, lighting and markers; clear state when power fails |
| E10 | Optional destructible interior props and shutters | P2 | M | Use existing damage/breach APIs; verify debris and cover invalidation |

## Recommended build order and concrete acceptance

- [ ] **B01/B02:** One repair and supply service point with a parked vehicle. Show before/after health, fuel and consumed item; cancel out of range. Add editor entries and save/load tests. Reuse `build.rs`, `world/built.rs`, `outpost.rs`, `vehicles/damage.rs`, `items.rs`; validate against existing service behavior.
- [ ] **C01:** First new civilian building. Plan-driven two-storey minimum with walkable ramp and roof, consistent colliders and sight lines, existing town panel damage where supported. Prove traversal by both player and vehicle before adding more floors.
- [ ] **C02:** One enterable original warehouse with distinct loading bay and office mezzanine. Reuse town plans/furniture and port assets where suitable. Validate infantry routes and cover at shelves.
- [ ] **C07 + E01/E02:** Placeable control room and one authored power transition with visible emergency light and a door. No global circuit network; test failure/restoration and nav.
- [ ] **C14/B09 + V02/W05:** Small standalone containment room with camera reconnaissance, one two-door sequence and power-state task. Prove it in a disposable map before touching existing mission layouts.
- [ ] **B11/E04:** Rescue one NPC and extract via existing vehicle or marker; test mission completion, cancellation and reset.
- [ ] **C12/B12:** Hydroponic/research module with reusable fixtures and one collection objective. Distinct lighting and clear player interactions.
- [ ] **All other IDs:** remain design proposals until prioritized with a small acceptance scenario and a named owner/branch.

## Shared implementation rules

- Game-specific plans, room roles, assets and interactions live in wiel-rts; renderer, physics primitives and reusable engine capabilities live in wiel-engine only when relevant to other games.
- Register placeable objects via stable keys in the editor; preserve previous custom-map files and reset behavior. Add explicit floor/collider/nav checks for buildings; check cover invalidation, fire/damage only where the existing implementation supports it.
- Prefer original modular meshes and existing material families. Reuse shell/interior/far LOD split; do not render every interior everywhere. Match Toaster and HIGH functionality and run deterministic before/after measurement.
- Treat each ID as its own small iteration; record screenshots from direct control and command view, scene counts, update/render timings, regression tests and CI status. No claims of implemented content until inspected in play.
