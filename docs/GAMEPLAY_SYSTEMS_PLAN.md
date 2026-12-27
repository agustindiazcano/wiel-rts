# Expanded Sandbox Physics, Ragdolls, Destruction, Perks, Weapon Customization & Fire Plan

> **Status**: Planned (2026-12-27)  
> **Related**: [docs/C_KERNELS_PLAN.md](C_KERNELS_PLAN.md) (C17 + Wide SIMD physics, BVH4, and spatial crowd kernels), [docs/ENVIRONMENT.md](ENVIRONMENT.md), [docs/TACTICS.md](TACTICS.md), [docs/ASSETS.md](ASSETS.md).

---

## 1. Enlarged `PHYSICS LAB` — Five-Zone Sandbox Arena

Expand `PHYSICS LAB` (`src/game/models/lab.rs`, `src/game/world/lab.rs`, `src/game/lab.rs`) from a single compact yard into a **140 × 140 m modular testing ground** with five dedicated zones so every physics and gameplay interaction can be benchmarked (Rust vs C17) and playtested interactively:

1. **Zone A — Classic Rigid-Body & Gravity Chamber**: Ball & crate pyramids (`< 1.0 cm` stability target), ramp, orbital gravity well (`CHAMBER`), zero/moon/game gravity toggles, explosions.
2. **Zone B — Destructible Building Yard**: A 2-storey modular wood/brick/concrete house + bunker + stairs (built from `town.rs`-style `Piece` panels) to test gunfire, explosives, kinetic wall impacts, bulldozer breaching, and structural collapse.
3. **Zone C — Ragdoll Range**: Static & moving human (`CharacterId`) and creature dummies next to walls, stairs, ledges, and explosive barrels to test hit-zone impulses, stair tumbles, sleeping/baking, and dragging.
4. **Zone D — Half-Life Object & Stack-Climbing Course**: 3–4 m high ledges/platforms surrounded by varied grab-able props (crates, metal drums, cans, stones, bricks, chairs, small tables) to test grabbing, charged throws, kinetic damage targets, and building climbable object stacks.
5. **Zone E — Fire & Propagation Yard**: Wooden shack, stacked timber crates, fuel drums & puddles, concrete firebreak walls, a cluster of flammable trees, and a water basin/extinguisher trigger to test wind-driven fire spread, charring, fuel/wood/tree consumption, and extinction.

---

## 2. C17 XPBD Ragdolls

- **Same C17 XPBD/TGS-Soft solver**: A humanoid ragdoll maps directly onto the engine's existing 13-bone skeleton (`wiel-engine/src/characters.rs`) using **11 particles** (`Pelvis`, `Chest`, `Head`, `Elbows ×2`, `Hands ×2`, `Knees ×2`, `Feet ×2`), **10 distance bones**, and **~6 angular/posture limit constraints** (no reverse knee/elbow hyperextension, head-chest separation).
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
- **Map policy**: Full structural destruction in `PHYSICS LAB`, `TOWN`, `SIEGE`, `RED MESA` constructions, and `OMAHA BEACH` bunkers; street-level/low-wall/glass/prop destruction in `BIG CITY` (preserving high-rise streaming towers).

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
