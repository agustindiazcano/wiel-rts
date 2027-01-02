# Expanded Sandbox Physics, Ragdolls, Destruction, Perks, Weapon Customization & Fire Plan

> **Status**: Planned (2026-12-27)  
> **Related**: [docs/C_KERNELS_PLAN.md](C_KERNELS_PLAN.md) (C17 + Wide SIMD physics, BVH4, and spatial crowd kernels), [docs/ENVIRONMENT.md](ENVIRONMENT.md), [docs/TACTICS.md](TACTICS.md), [docs/ASSETS.md](ASSETS.md).

---

## 1. Enlarged `PHYSICS LAB` — Five-Zone Sandbox Arena

> The size and the stations with buttons are in section 15, which goes over what this section says about the size.

Expand `PHYSICS LAB` (`src/game/models/lab.rs`, `src/game/world/lab.rs`, `src/game/lab.rs`) from a single compact yard into a **140 × 140 m modular testing ground** with five dedicated zones so every physics and gameplay interaction can be benchmarked (Rust vs C17) and playtested interactively:

1. **Zone A — Classic Rigid-Body & Gravity Chamber**: Ball & crate pyramids (`< 1.0 cm` stability target), ramp, orbital gravity well (`CHAMBER`), zero/moon/game gravity toggles, explosions.
2. **Zone B — Destructible Building Yard**: A 2-storey modular wood/brick/concrete house + bunker + stairs (built from `town.rs`-style `Piece` panels) to test gunfire, explosives, kinetic wall impacts, bulldozer breaching, and structural collapse.
3. **Zone C — Ragdoll Range**: Static & moving human (`CharacterId`) and creature dummies next to walls, stairs, ledges, and explosive barrels to test hit-zone impulses, stair tumbles, sleeping/baking, and dragging.
4. **Zone D — Half-Life Object & Stack-Climbing Course**: 3–4 m high ledges/platforms surrounded by varied grab-able props (crates, metal drums, cans, stones, bricks, chairs, small tables) to test grabbing, charged throws, kinetic damage targets, and building climbable object stacks.
5. **Zone E — Fire & Propagation Yard**: Wooden shack, stacked timber crates, fuel drums & puddles, concrete firebreak walls, a cluster of flammable trees, and a water basin/extinguisher trigger to test wind-driven fire spread, charring, fuel/wood/tree consumption, and extinction.

---

## 2. C17 XPBD Ragdolls

- **Same C17 XPBD/TGS-Soft solver**: A humanoid ragdoll maps directly onto the engine's existing 13-bone skeleton (`wiel-engine/src/characters.rs`) using **11 particles** (`Pelvis`, `Chest`, `Head`, `Elbows ×2`, `Hands ×2`, `Knees ×2`, `Feet ×2`), **10 distance bones**, and **~6 angular/posture limit constraints** (no reverse knee/elbow hyperextension, head-chest separation).
- **As built** (`ragdoll.rs`, `csrc/phys/phys_ragdoll.h`): **13 particles**, with both shoulders and both hips instead of chest and pelvis, so that the trunk has a front and knees know which way they bend. 16 rigid distances, 18 least distances, two knees and four limits for thighs and head. It works in `PHYSICS LAB` and on the maps (`limp.rs`), where each body carries its own patch of ground.
- **Fixed lightweight pool**: **12–24 active ragdolls** (`PHOTOREAL`: 24; `TOASTER`: 8–10) = at most **264 particles** (< 0.15 ms/frame in C17 AVX2).
- **Bake-and-sleep**: Active physics runs for **1.5–3.0 s** until settling; on sleep, the ragdoll exits the C17 solver and freezes its final `[Mat4; 13]` pose for the 55 s `LINGER` lifetime (**0 CPU while asleep**). Anything that touches the body wakes it back into the active pool: **bullets and melee hits (impulse on the bone that was hit)**, nearby blasts, thrown objects and debris, vehicles, losing the floor under it, and player dragging (`zombie/bodies.rs::Held`). It starts from the frozen pose, without a jump, and freezes again in the new one. If the pool is full, the ragdoll that has moved the longest is frozen first.
- **Environment-only collisions**: Ragdoll particles collide against terrain heightfield, `TOWN` floors/stairs, vehicles, and the static **BVH4** — skipping dense ragdoll-vs-ragdoll particle pairs (optional coarse torso sphere only) to avoid pile explosions.
- **Hit-zone death impulse**: Initialized from the exact death-frame pose + velocity + directional impulse applied to the hit zone (`ballistics.rs`: head/torso/legs).
- **Renderer integration**:
  - Humans (`CharacterId`): ready today — reconstruct the 13 `Mat4` bone transforms from the 11 particle positions.
  - Zombies/aliens (`CreatureInstance`): add a small skinned-corpse shader path for the 12–24 active corpses reusing existing per-vertex `part_id` (`Vertex::normal.w`) — zero mesh changes needed.

---

## 3. Modular Building Destruction & Structural Collapse

- **Level 1 — Modular Panel Destruction (*Men of War* / *Bad Company 2* style)**:
  - Subdivide destructible walls, windows, floors, stairs, and roofs (matching `models/town.rs::Piece`) into discrete structural panels (`2–3 m` segments) with material type (`Wood`, `Brick`, `Concrete`, `Metal`, `Glass`) and HP.
  - On destruction: mark panel destroyed, spawn **4–8 physical debris chunks** in the C17 solver (circular pool of **64–128 active debris chunks**, sleeping in 2–3 s, dealing kinetic damage on falling impacts), trigger **6-way volumetric smoke** (`wiel-engine v0.1.10`) to mask the swap, and rebuild only that building's mesh slice via **single-mesh vertex update in `wiel-engine`** (0 extra draw calls) + invalidate nearby static shadow cache.
- **Level 2 — Structural Support Graph Collapse (`csrc/phys/struct_graph.c`)**:
  - Store an adjacency + ground-anchor bitset per building. When load-bearing columns/walls break, run a fast C17 BFS (< 20 µs) to detect disconnected upper pieces → detach them as falling rigid blocks/debris that crush units below and leave rubble piles.
- **Real tactical coupling**:
  - **BVH4 `active_mask`**: clearing 1 bit (`active_mask[panel_id] = 0`) in $O(1)$ immediately opens lines of fire (`ballistics.rs`), sight (`senses.rs`), and physics collisions without rebuilding the BVH4.
  - **Dynamic cover (`cover.rs`)**: half-destroyed walls downgrade from high cover to **low crouch cover**; fully destroyed walls evict cover spots so AI relocates.
  - **Dynamic navigation (`nav.rs`, `nav/floors.rs`)**: clearing destroyed wall cells lets squads, hordes, and bulldozers breach through holes; collapsing stairs/floors invalidates upper-floor links and drops units standing above.
- **Map policy (updated — universal rule)**: See [WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md](WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md). **All buildings across all maps** (including `TOWN`, `SNOW TOWN`, `SIEGE`, `RED MESA`, `OMAHA BEACH`, `BIG CITY`, and custom/Blueprint maps) must be destructible with playable interiors and structural collapse (using floor-band / staged collapse for `BIG CITY` high-rises), paired with indoor/outdoor portal culling and tank/heavy-vehicle kinetic wall breaching.

---

## 4. Half-Life-Style Object Manipulation, Charged Throws & Stack-Climbing

Builds directly on existing `src/game/haul.rs`, `world/loose.rs`, `world/hull.rs`, and `leap.rs`:

### A. Grab Any Physical Object (Half-Life 2 Hold Constraint)
- Extend grabbing beyond `Loose` crates/drums to **any physical prop within weight limit**: cans, bottles, stones, bricks, rubble chunks, crates, chairs, small tables, barrels, weapons, and ragdoll bodies.
- **Physics hold**: Held objects track a target point in front of the camera via a bounded spring/PD constraint (colliding with walls/floors instead of clipping through them, and dropping automatically if jammed or pulled past break distance).
- **Light vs. heavy grip**: Light objects (`< 10 kg`, e.g. cans, stones) hold one-handed with zero walk penalty; medium (`10–45 kg`, crates/chairs) use two hands with mass-scaled speed factor; heavy (`45–175 kg`, barrels/bodies) drag or sling over the shoulder.

### B. Charged Throws Scaled by Player Strength & Material Damage
- **Hold-to-charge throw** (hold primary button while carrying an object; release to throw, or right-click / `E` to place gently):
  - Short tap: gentle toss / drop (`~0.35×` impulse) for precise stacking.
  - Hold (`0.15–0.90 s` charge bar on HUD): scales launch impulse by **player strength** (base + Perks + Exosuit multiplier):
    `speed = clamp(base_impulse * strength_mult * lerp(0.35, 1.85, charge) / mass, v_min, v_max)`
- **Material-aware impact rules**:
  - **Light/soft** (cans, plastic, food): long throw range, generates distraction noise in `senses.rs`, `0` or negligible HP damage (minor stagger on headshot).
  - **Hard/dense** (stones, bricks, metal parts, crates, barrels): deals kinetic damage `hardness * 0.5 * mass * v^2 / PER_DAMAGE` (building on `haul.rs::PER_DAMAGE`), applies stagger/knockback, and can fracture fragile props (wooden crate splinters; fuel drum ruptures and spills `Stuff::Fuel`).

### C. Standing On & Climbing Stacks of Grabbed Objects (Half-Life Prop Stacking)
- **Unified support surface**: Every settled/rigid stackable prop (crates, barrels, tables, rubble blocks) registers its top AABB/OBB with the player foot-support query (`World::settle` / `Player::height` / `leap.rs`), enabling **jumping onto a crate** and **building staircases/pyramids of crates** to scale 3–4 m walls, ledges, or windows on every map (resolving the `PENDING.md` climbing gap).
- **Anti-prop-fly guard**: The object currently held in the player's hands is **strictly excluded** from foot-support queries (you cannot stand on what you are carrying).
- **Stable player-on-stack physics**: Player weight transfers safely into the C17 TGS-Soft/AVBD stack without jittering asleep crates or launching the player; leaning too far off an unstable narrow stack tips it naturally.

---

## 5. Per-Unit Kill Counter, XP Levels & Shop-Gated Perks (`src/game/perks.rs`)

Zero-heap, data-driven progression usable across tactical maps, `PHYSICS LAB`, and custom maps:

### A. Per-Unit Kill Counter & Experience Level
- Track **`kills: u32`**, **`xp: u32`**, and **`level: u8`** **individually for every unit** — both the `Player` and every `Ally` in the squad (`allies.rs`).
- Display each unit's kill count and rank/level on the HUD squad roster strip, unit inspection/bodycam view, and shop/inventory screen (rewarding players for keeping veteran squadmates alive and rescuing downed marines).
- XP sources: kills (weighted by enemy tier — Shambler vs. Brute/Queen/Walker), rescues/revives, mission objectives, and demolitions.

### B. Shop Economy + XP Level Gating (`shop.rs`)
- **Perks, high-tier gear, and advanced weapon attachments are purchased in the Shop (`B` / `Tab`) with Gold**, while **higher tiers stay locked until the unit/player reaches the required Experience Level** (e.g., Level 1, 3, 5, 8).
- In `PHYSICS LAB` and sandbox mode, perks/XP/gold can be unlocked or toggled freely via console (`perk add/clear`, `xp`, `gold`) for instant testing.

| Branch | Perk | Example Level Gate | Concrete Gameplay & Physics Effect |
|---|---|---|---|
| **Brawn / Strength** | `Strong Back` (Tiers 1–2) | Lv 1 / Lv 4 | Raises `LIFT` (45 → 65 → 85 kg) and `SLING`/`DRAG` limits; reduces carry movement penalty. |
| **Brawn / Strength** | `Power Throw` (Tiers 1–2) | Lv 2 / Lv 5 | Boosts charged-throw `strength_mult` (+35% / +75% impulse & reach) and kinetic impact damage of stones, crates, and drums. |
| **Brawn / Strength** | `Breacher` | Lv 3 | Higher structural damage vs. doors, barricades, and destructible walls; stronger melee/shove knockback. |
| **Agility / Parkour** | `Climber` | Lv 1 | Higher jump & vault reach (`leap.rs`), smoother mantling onto stacked crates/ledges, faster stamina (`gait::Breath`) regen. |
| **Agility / Parkour** | `Evader` | Lv 3 | Faster lateral dodge (`dodge.rs`) and lower sprint/dodge breath cost. |
| **Fieldcraft / Combat** | `Fast Hands` | Lv 2 | Faster reloads, weapon swaps, and throw-charge speed. |
| **Fieldcraft / Combat** | `Sapper / Pyro` | Lv 4 | Wider blast structural radius, faster fire ignition, partial heat/smoke resistance. |
| **Fieldcraft / Combat** | `Field Medic` | Lv 2 | Faster ally revive/heal and improved infection resistance. |

---

## 6. Modular Weapon & Attachment Customization System (`src/game/attachments.rs`)

Replaces baked-in attachments on detailed PHOTOREAL models (`src/game/models/firearms.rs`) with a full **modular weapon rail & customization system** (resolving the open attachment design item in `PENDING.md`):

### A. Attachment Slots & Concrete Stat Modifiers
Every customizable firearm defines compatible socket anchors `(pos, rot)` for each rail slot so attachments can be **attached, detached, or swapped live** (via Inventory `I`, a dedicated customization panel, or Shop `B`):

| Slot | Attachments | Visual & Gameplay Effects |
|---|---|---|
| **Optic (Top Rail)** | Iron Sights (default), Red Dot / Reflex, Holographic, 2×–4× Tactical Scope, Long-Range Scope | Changes ADS sight picture & zoom level, ADS transition speed (`ads_speed`), and long-range spread tightening; replaces hardcoded sniper-only zoom. |
| **Muzzle** | Bare, **Suppressor / Silencer**, Compensator / Muzzle Brake, Flash Hider | **Suppressor**: cuts gunfire hearing radius in `senses.rs` dramatically + suppresses muzzle flash (slight velocity/falloff trade-off). **Compensator**: lowers vertical recoil climb. **Flash Hider**: hides flash in night/stealth ops. |
| **Side Rail** | None, **Tactical Laser Sight**, **Weapon-Mounted Flashlight** | **Laser**: projects visible red/IR beam & dot (1st & 3rd person), tightens hip-fire spread, toggleable (smart enemies can spot visible laser in stealth). **Flashlight**: weapon-aligned light beam integrated with `gear.rs` (`L`). |
| **Stock** | Folded / No Stock, Standard Stock, Tactical / Heavy Stock | **No/Folded Stock**: faster sprint-to-fire, ADS, and movement speed, higher recoil. **Heavy/Tactical Stock**: reduces recoil & ADS breathing sway, slightly heavier weight. |
| **Underbarrel** | None, **Foregrip**, **Bipod**, Underbarrel Launcher *(rifle-class)* | **Foregrip**: cuts horizontal recoil & sustained burst spread. **Bipod**: huge stability bonus when prone or braced on low cover. |
| **Magazine** *(tier 2)* | Standard, Extended Mag, Quick-Draw Mag | Trades capacity vs. reload time and backpack weight (`items.rs`). |

### B. Rendering, Economy & Inventory Integration
- **Modular attachment meshes**: Separate lightweight sub-meshes attached at per-weapon rail sockets in both **FPS viewmodels** and **3rd-person world weapons** (zero duplicate full-weapon models per combination).
- **Shop + XP Gating + Loot**: Attachments are real items in `items.rs` / `bag.rs`, purchasable in `shop.rs` with **Gold** once the required **Experience Level** is reached, lootable from armories/crates, and swappable between compatible weapons (for both the player and squadmates).
- **Live Controls & Sandbox**: Detach/attach directly from inventory/customization overlay (and via console `attach optic|muzzle|rail|stock|underbarrel <kind|none>` for instant testing).

---

## 7. Fire Propagation, Thermal Material Consumption & Burning Trees (`src/game/fire.rs`)

Upgrades existing `src/game/hazards.rs` ground pools (`Fuel`, `Fire`, `Water`) into a full systemic fire simulation running at **5–10 Hz** within strict UHD 620 budgets:

### A. Per-Material Thermal Properties
| Material | Ignition Time | Burn Rate / Fuel | Visual & Structural Outcome When Consumed |
|---|---|---|---|
| **Fuel / Oil puddles & drums** | Instant (`~0.1 s`) | High heat (`3.0`), burns out in `12–20 s` | Rapid flash spread across connected fuel trails; leaves dark scorched stain; nearby drums cook off and detonate. |
| **Wood** (crates, furniture, barricades, doors, `TOWN` timber walls/floors) | Medium (`1.5–3.0 s`) | Moderate heat (`1.5`), burns `15–35 s` | Progressive **char tint** (wood → dark brown → blackened charcoal); when `fuel_left == 0`, prop/wall **breaks apart & collapses** (triggers Level 1/2 destruction + updates `Nav` & `cover.rs`!). |
| **Trees & Foliage** (`StreetTree`, jungle/forest trees, dry grass) | Fast canopy (`1.0–2.0 s`), slower trunk | Burns `20–45 s` | Spreads **tree-to-tree** downwind; foliage shifts green → ember orange → blackened; when consumed, canopy disappears and trunk either falls (physical log) or leaves a charred stump (updating cover & sightlines). |
| **Stone / Brick / Concrete / Metal** | Incombustible | `0` | Acts as a **natural firebreak** (blocks thermal spread rays via BVH4); accumulates soot darkening only. |

### B. Wind-Driven Propagation, Extinction & Performance Caps
- **Wind-biased spread**: Active fire nodes radiate heat to nearby flammable props, building `Piece`s, trees, and fuel pools within a radius elongated along the active wind vector (`weather.rs`), checked against the static **BVH4** so fire cannot jump through solid stone walls.
- **True extinction**: `Stuff::Water` pools, rain (`weather.rs`), submerging burning objects in `WATER LAB` / rivers, or fire-suppression gear rapidly reduce `heat` and extinguish flames, leaving wood partially charred and structurally weakened.
- **Hard UHD 620 budgets**:
  - Coalesce fire nodes within `< 1.5 m`; cap at **48–64 active fire emitters** total.
  - Reuse existing **6-way volumetric smoke** + Blackbody fire particles + top **4–6 nearest fire point lights** within the 12-light engine budget.

---

## 8. Integrated Execution Order

1. **Phase 0–2 (C17 Core + Enlarged `PHYSICS LAB`)**: Build C17 + Wide SIMD solver (`phys_integrate`, `phys_broadphase`, `phys_solve` TGS-Soft/AVBD, `phys_static` BVH4 + heightfield, `phys_water`), expand `PHYSICS LAB` into the 5-zone arena, validate Rust vs C17.
2. **Phase 3A (Ragdolls)**: 11-particle XPBD ragdolls + bake-and-sleep in Zone C of `PHYSICS LAB` → main maps.
   - **Phase 3A.2 (Vehicle Physics, section 9)**: mass and impulses in crashes, people thrown as living ragdolls, breakable street objects, then crushing, bicycle and train.
3. **Phase 3B (Half-Life Grab, Charged Throws, Stack-Climbing, Per-Unit Kills/XP & Shop Perks)**: Upgrade `haul.rs`, player support over physical stacks (anti-prop-fly), material kinetic damage, per-unit kill/XP/level tracking (`player.rs`, `allies.rs`), and Shop+XP-gated `perks.rs` in Zone D → main maps.
4. **Phase 3C (Modular Building Destruction + Support Collapse)**: Subdivided `Piece` panels, `struct_graph.c` BFS, BVH4 `active_mask`, `wiel-engine` single-mesh update, `nav.rs`/`cover.rs` sync in Zone B → `TOWN` / `SIEGE` / `RED MESA` / `OMAHA BEACH`.
5. **Phase 3D (Systemic Fire Propagation & Consuming Wood/Fuel/Trees)**: `fire.rs` thermal propagation with wind + BVH4 firebreaks + charring/collapse in Zone E → main maps.
6. **Phase 3E (Modular Weapon & Attachment Customization)**: Per-weapon rail sockets & detachable attachment meshes (optics, suppressor/muzzle, laser, weapon flashlight, stock, foregrip/bipod, magazines) integrated with `shop.rs` (Gold + XP level gate), `items.rs`/`bag.rs`, `senses.rs`, and `models/firearms.rs`.
   - **Sections 10 to 15**: the panel with `START`, `CLEAN` and `RESET` and the bigger lab go first, since every other piece is tried there. Then each system brings its station: orders to carry with Phase 3B, doors, fences and craters with Phase 3C, types of ground with the vehicles, swimming after the ragdolls, and ropes and falling aircraft at the end.
   - **Section 16** (`TOWN` with physics) starts in `light` as soon as the ragdolls work, and grows with each system. **Section 17** (giants) goes after ragdolls and throws.
7. **Phase 3F (Spatial Crowd AI & Batched LOS)**: Fused 2D CSR SIMD separation + bit-packed BFS/HPA\* + BVH4 batched LOS (>2,000–5,000 hostiles).

---

## 9. Vehicle Physics: Crashes, Crushing, Breakable Objects & Running People Over

**Today** (`vehicles/wheels.rs`, `Game::run_over`): vehicles have no mass. Driving is by hand-made formulas; a wall pushes the hull out and takes speed away (`bump`); against BIG CITY traffic each side gives way by half, so a bus and a motorcycle push the same (`ram_traffic`). Whoever drives over 4 m/s (the bulldozer, 1.5) hurts only the hostiles, by speed. No car is dented, no object breaks, nobody flies. There are no trains nor bicycles.

### A. Mass and Energy Decide Who Wins
- Each `Spec` gets a mass (first values, to tune by hand): bicycle 15 kg, motorcycle 200, car 1,400, SUV 2,200, ambulance 4,000, truck 9,000, bus 13,000, APC 18,000, medium tank 30,000, battle tank 60,000, locomotive 120,000 and more with its wagons.
- A crash is an impulse at the point of contact, with the relative speed and both masses: the light one is thrown, spins and may roll over; the heavy one hardly slows down. Damage comes from the energy that each one absorbs.
- **Train against truck**: the train goes on and drags it. **Car against bicycle**: the bicycle flies and its rider becomes a ragdoll. **Two similar cars**: both stop and are dented. **Tank over a car**: it climbs onto it and crushes it.
- Driving keeps its handling: the solver takes over a vehicle only from a strong hit until it settles. Parked ones sleep.

### B. Damage and Crushing of Vehicles
- Health by zones (front, back, sides, roof, wheels, engine): dents, broken glass, smoke, a lost wheel that pulls to its side, engine off, fire and explosion (section 7).
- **Crushed**: over a limit of energy, or under tracks, it changes to a flattened wreck, which stays as an obstacle and as cover. Deformation is by a few states of each model, not of every vertex, to keep the budget of the UHD 620.
- Who is inside takes damage by the change of speed; without a seat belt (motorcycle, bicycle, bed of a truck) they are thrown.

### C. Objects That Break or Fall
- Each prop says how much it holds: signs, fences, hydrants, benches, trash cans, bus stops and traffic lights break or fall; lampposts and trees fall away from the hit if the vehicle is heavy enough, and stop a car if not. Crates and drums are pushed; walls use the panels of section 3.
- What falls hurts whoever is under it, and updates colliders, paths and cover.

### D. Running People Over Does Not Always Kill
- Damage by relative speed, mass and height of the front. First values for a car: under 15 km/h, a push; 15 to 30, knocked down with light wounds; 30 to 50, thrown and badly hurt, may be left bleeding (`allies/rescue.rs`) or with hurt legs (`harm.rs`); over 50, likely death. Armor helps; wheels or tracks over somebody on the ground are much worse.
- **A living ragdoll**: whoever survives flies as a ragdoll, stays down 1 to 4 s and gets up from the pose where they ended (blend to a get-up animation), or stays wounded for a medic. The dead freeze as in section 2.
- A low front throws them over the hood; a high one (bus, truck, train) throws them ahead. The body may hit walls and other people.
- It holds for everybody: hostiles, squad, player on foot, civilians and pedestrians, hit by any vehicle, traffic included. Big creatures are not thrown: they stop a car or push it.

### E. New Models, Tests and Limits
- Bicycle (parked and with a rider in BIG CITY) and train (locomotive and wagons over a fixed track, with a level crossing).
- A crash track in `PHYSICS LAB`: ramp, wall, rows of posts, dummies and pairs of vehicles, with a console command to launch one against another at a given speed.
- Tests: momentum is kept; the lighter always changes speed more; a 15 km/h hit never kills a healthy soldier; a train does not stop for a truck; everything settles and sleeps.
- At most 8 vehicles in the solver at once; far traffic keeps its rails.

---

## 10. The Squad Lifts, Carries and Throws on Orders

**Today**: the player lifts up to 45 kg, throws with a fixed impulse, slings bodies up to 125 kg and drags them up to 175 kg (`haul.rs`). The squad only carries and drags the wounded (`allies/rescue.rs`). Nobody drags crates, and there is no order to carry a thing.

- **The player drags heavy things too**: crates, drums, and furniture over 45 kg are dragged or pushed like a body, slower with the weight and the ground (section 13). Over the limit of one person it says how many are needed.
- **Strength**: `LIFT`, `SLING`, `DRAG` and the impulse of a throw come from the strength of each unit (class, perks, exosuit, wounds, tiredness), for the player and the squad alike.
- **Orders at the crosshair (`J`) and in the command view**, new `WorkOrder`s: `PICK UP`, `CARRY IT THERE` (two clicks: the thing, then the place), `DRAG IT THERE`, `KEEP IT IN YOUR HANDS`, `PUT IT DOWN`, `THROW IT THERE`, `STACK IT ON TOP`, `BRING IT TO ME` and `LOAD IT IN THE VEHICLE`. They work with things, bodies and the wounded.
- **Between two or more** for what one cannot lift: they walk at the same pace, and it falls if one is hit.
- Whoever has the hands full cannot shoot a rifle; if attacked they drop it, fight, and go back to the job. The HUD shows what each one carries.
- Soldiers climb onto what was stacked (`leap.rs`), and paths learn of what was moved.

## 11. Aircraft: Shot Down, Crash Landings and Loads on Ropes

**Today** (`vehicles.rs`): an aircraft that touches a building slides along it without damage, two of them push each other apart softly (`keep_apart`), and none of them hurts who is under it.

- **In the air they crash**: helicopters, the dropship, the V-22, fighters (F-35 included) and drones against each other, by mass and speed: a drone breaks against a helicopter, two helicopters lose their rotors and fall, a fighter destroys both. The dropship, much heavier, pushes the rest away. Pilots of the game avoid each other; the crash is for when they cannot.
- **Against buildings, trees, towers and cables**: a slow touch only scrapes; a strong one breaks rotors or a wing, brings the aircraft down and opens the wall by panels (section 3). Rotors that touch anything break.
- **Flying low runs people over**: the hull, the skids and the rotors hit whoever is in the way, who flies or dies as in section 9.D. **Landing on top of somebody crushes them.** The wash of the rotors and of the engines pushes light things and whoever is very near.
- **Shot down by missiles**: a hit damages an engine, the tail rotor or a wing. The aircraft loses control in its own way: a helicopter spins, a plane glides or dives, with smoke and fire. A light hit still lets it land.
- **It does not vanish on the ground**: it hits with its mass and speed, **slides along the ground** on its belly, throws earth and sparks, turns, loses wings, tail and rotors, and hits what is ahead: trees, fences, vehicles, houses (section 3) and people (section 9). It stops by friction, leaves a furrow, and may burn and explode afterwards. The wreck stays as an obstacle and as cover.
- **Who is on board** takes damage by the crash: some die, some come out wounded and need rescue.
- **Ropes**: chains of particles in the C17 solver, with a limited length and a breaking load. Soldiers go down them (fast rope) or hang from them while the helicopter moves; they sway, can be shot and can fall.
- **Sling load**: hook a container, a crate or a vehicle, lift it and take it somewhere. Its weight pulls the helicopter, makes it slower and swings; letting go too high breaks it or crushes what is under it. The rope can be cut or shot.

## 12. Craters, Explosions, Doors and Fences

- **Craters**: explosions and crashes dig the ground, by power and by type of ground (deep in earth, sand and snow; only a mark and rubble on concrete). The relief changes for real: feet, wheels, water that fills it, cover and paths. A pool of craters of limited number and size; the oldest shallow ones are filled first. It needs the update of a single mesh in the engine and shares the ground of the map editor (`Land`).
- **Explosions push everything** by mass and distance: bodies, the living (section 9.D), objects, vehicles and debris. Walls shelter from them.
- **Houses**: section 3, with roof, floors, stairs, windows, furniture inside and collapse.
- **Doors by material**: a wooden one splinters by parts with bullets, kicks, axes, vehicles and explosions, and can be broken through. **A metal one never breaks into pieces: it is only knocked down whole**, off its hinges, with a breach charge, an explosion, a vehicle or enough blows; it dents, falls as a heavy slab, crushes whoever is behind it and can be dragged and used as cover. Glass ones shatter. It extends `barriers.rs`, where doors go from intact to broken with no pieces.
- **Fences**: wood breaks by boards; wire mesh bends and lies down under a vehicle, and lets bullets and sight through; bars and railings bend or come off; barbed wire hooks and wounds; stone walls break by panels.

## 13. Types of Ground

One table for everybody (people, wheels, tracks, ragdolls and objects), with friction, sinking, drag, slope that can be climbed, noise of steps, dust or splashes, and tracks left behind:

| Ground | What changes |
|---|---|
| Concrete, asphalt | The reference: full grip |
| Earth | A little less grip, dust; becomes mud with rain |
| Grass | Less grip when wet, quiet steps |
| Sand | Sinks, slow running, wheels skid and dig in; tracks do well |
| Mud | Very slow, wheels get stuck and need a push or a tow; dirties |
| Snow | Slow by its depth, quiet, footprints and wheel tracks |
| Ice | Hardly any grip: people slip and fall if they run and turn, vehicles skid, things slide far; thin ice breaks under weight |
| Water to the ankle, knee and waist | Slower with the depth; at the waist no running nor prone, weapons held high, engines may stall; what floats is carried by the current |

## 14. The Living and the Dead in Water

- **The living**: over the chest they swim, with their weight against them: a heavy armor or load tires them and sinks them, and they may drop it. They hold their breath, look for the surface and for a way out, help the wounded and drown if there is none. It holds for the player, the squad, civilians and hostiles, each creature in its way (some swim, some sink and walk, machines short out).
- **The dead and the fainted**: ragdolls with buoyancy. They float face down or sink, by weight and gear, and go with the current and the waves.
- **Things** float or sink by their density, as they already do in `WATER LAB`.

## 15. Stations of the `PHYSICS LAB`

It replaces the size of section 1: the yard of 140 × 140 m is too small for vehicles and aircraft. **About 400 × 400 m**, with a landing strip, roads that join the stations, signs with their names, and a sky high enough to fly. Only the stations near the player are simulated and drawn in detail; the others sleep. The five zones of section 1 are stations too.

**Nothing starts by itself.** Each station has a panel with real buttons, used with `E` or by shooting them:
- **`START`** (one or several, one for each experiment), **`CLEAN`** (takes away what is loose: bodies, debris, wrecks, fire, water and craters) and **`RESET`** (leaves the station as new, ready to repeat).
- Where it makes sense, `-` and `+` for the speed, the weight, the amount or the type of ground, and `SLOW MOTION`.
- A general panel at the entrance: `CLEAN ALL`, `RESET ALL`, and a lift or a fast trip to each station. The same from the console: `lab station NAME start|clean|reset`, for tours and tests.

| Station | What its buttons do |
|---|---|
| **Crashes** | Launches one vehicle against another, chosen by type and speed: car and bicycle, truck and car, train and truck, tank over a car; and against a wall, posts and a fence |
| **Run over** | A vehicle at the chosen speed against living units, dummies and bodies, standing, running, in a line or lying down |
| **Living units and explosions** | A group of living units, and a grenade, a mine, a drum or a bomb among them; with and without a wall in between |
| **Helicopter with soldiers** | Soldiers on ropes: goes down, flies with them hanging, and sets them down |
| **Helicopter with a load** | Hooks a container, a crate or a car on a rope, takes it around and lets it go; the player can fly it |
| **Shoot them down** | Helicopters and planes pass by; missiles from a launcher of the player or from a battery at the push of a button |
| **Crashes in the air** | Two aircraft chosen by type against each other or against a tower, and a low pass over a group of living units |
| **Crash landing** | A plane comes down on its belly, slides and goes through trees, fences, cars and a house |
| **Glass tank** | A big box of glass that floods and drains, with crates, drums, furniture, bodies and living units that swim and float; the glass can be broken and the water comes out |
| **Crushing** | Drops a crate, a container, a car or a safe on a living unit, a dummy or a vehicle, from the chosen height |
| **Types of ground** | Parallel lanes of every type of section 13, flat and on a slope; sends along all of them, at once, a soldier, a car, a truck, a tank or a sliding crate, and shows times and distances |
| **House and doors** | Houses of wood, brick and concrete; a row of doors (wood, metal, glass) and one of fences of each type; charge, vehicle, bullets or blows, and collapse |
| **Craters** | Explosions of growing power over each type of ground |
| **Strength** | Things from a can to a container with their weight written on them, targets for throwing, ledges to reach by stacking crates, and a squad to give the orders of section 10 to |
| **Fire** | Section 7 |
| **Giants** | The squid with tentacles and the golems of section 17 |

- **Done (2026-12-27)**: the yard of 400 × 400 m, the desks with `START`, `CLEAN`, `RESET`, `-` and `+`, the general desk with its trips, slow motion, `lab station` and the test of a hundred rounds (`lab/stations.rs`), with the stations that the solver allows today: pyramids, ramp, orbits, rain, crash and crushing. The ones of the table come with their systems: add a row to `STATIONS`.
- **Safe**: the living units of the lab are of nobody's side, give no gold nor experience, and come back with `RESET`.
- **Measure**: each station shows its bodies and the milliseconds of its physics, with Rust and with C17. Each one gets a script in `sandbox/` and a limit of cost on the UHD 620.
- **Tests**: `START`, `CLEAN` and `RESET` of every station a hundred times leave no body, no memory and no collider behind.

---

## 16. Maps with Physics: TOWN First

**Today** only the two labs use the solver. The rest have boxes that stop things, and hand-made falls (`world/loose.rs`, `zombie/bodies.rs`).

- **`TOWN (PHYSICS)`**, `map townphysics`: the same town, built by the same code (`world/town.rs`), with everything on: ragdolls, crashes and running over, loose objects, doors, fences and houses that break, craters, fire and aircraft that crash. The usual `TOWN` stays as it is, to compare both and for slow PCs.
- **Its 36 buildings can be destroyed** (section 3): walls, windows, doors, floors, stairs and roofs by panels, with bullets, explosives, vehicles, the bulldozer and aircraft that fall. Without what holds it, a building comes down on whoever is inside or next to it, and leaves rubble to climb and take cover in. Paths, sight and cover change with it, for the squad and for the enemies.
- **Fires** (section 7): they start with fuel, incendiaries, explosions or a burning vehicle, enter through the windows, go from room to room and from house to house with the wind, burn furniture, wood and trees, and weaken the building until it falls. Brick and concrete stop them; rain, water and extinguishers put them out. Smoke hides and chokes; people and enemies run away from the fire, and the squad can be sent to put it out or to take somebody out.
- **A switch, not a copy**: each map declares `physics: off | light | full`, with a row in the settings (`light`: only ragdolls and loose objects). Maps made in the editor choose it too.
- **How a town fits in the budget**: only what is near the player or the camera, or was just hit, is awake; the rest sleeps and costs nothing. Limits on bodies, debris and fires, with the oldest ones frozen first. Without `c-kernels` it falls to `light`.
- Then, by order: `HOSPITAL SIEGE`, `RED MESA`, `OMAHA BEACH`, `FORTRESS ISLAND` and `BIG CITY` (at street level).
- **Before calling it done**: frame time of `TOWN` with physics off, light and full on the UHD 620, at rest and with a house falling.

## 17. Giants That Grab, Throw and Fall

Two stations more for the `PHYSICS LAB` (section 15), **asleep until their `START`**. They also serve as bosses in other maps afterwards.

- **Giant squid**: a new body of 10 to 15 m (the `Squid` of today is about 2 m tall and stays). Its tentacles are chains in the solver that reach for a target: they **grab** units, objects and cars, lift them, shake them, squeeze them and **throw them**; they sweep the ground and whoever is hit flies as a ragdoll (section 9.D). Shooting a tentacle makes it let go, and enough damage cuts it off. On land and in a pool.
- **Golem**: a new body of stone of 6 to 8 m. It fights a group of enemies: punches, stomps, sweeps, and **grabs one to throw them against the others**. It also lifts cars and rocks.
- **Golem against golem**: blows have mass. A strong one makes the other step back, lose balance and **fall, crushing whoever is under it** and breaking walls and vehicles; it stays down a while and gets up. Pieces of stone come off, which are objects too.
- **How they move**: animation gives the pose and the solver pulls towards it with a limited force, so a blow takes them out of it. Balance is a number that blows lower: at zero, it is a ragdoll of many tons.
- **Whoever is grabbed**, if alive, may shoot, struggle and be let go; the player too. Survivors of a throw get up or stay wounded, as in section 9.
- Buttons: `SQUID AGAINST SOLDIERS`, `SQUID AGAINST INFECTED`, `GOLEM AGAINST A GROUP`, `GOLEM AGAINST GOLEM`, `PUSH THE GOLEM`, besides `CLEAN` and `RESET`.
- Limits: two giants awake at once, up to 8 tentacles of 10 links each.
