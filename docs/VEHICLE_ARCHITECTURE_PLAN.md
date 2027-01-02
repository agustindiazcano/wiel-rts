# Unified Vehicle Entity, Crew, Seats, Interiors & Aviation Plan

> **Scope**: Establish a single, crystal-clear architectural definition of the **Vehicle** entity across Land, Sea, Subsurface, Air, and Space in Wiel RTS — enforcing neutral ownership, mandatory live operators (except remote-controlled UAVs), unified FPS-like weapon controls, a universal vehicle inventory, a multi-role seat/station system, walkable interiors and cabin/cockpit views (V-22 Osprey, Black Hawk, Chinook, Dropship, warships), helicopter fast-roping and sling-load ropes, parachutes, tactical air strikes, realistic airplane takeoff/landing gameplay, AC-130 gunship, dedicated crew models, AI hold/orbit modes, and a large Combined-Arms Test Map.
>
> **Companion Plans**:
> - Driving physics, traction, suspension, motocross & Jet Ski: [docs/VEHICLE_PHYSICS_PLAN.md](VEHICLE_PHYSICS_PLAN.md)
> - Zone damage, fire & rollover: [docs/VEHICLE_DAMAGE.md](VEHICLE_DAMAGE.md)
> - Submarine & deep-sea ecosystem: [docs/DEEP_SEA_AND_SUBMARINE_PLAN.md](DEEP_SEA_AND_SUBMARINE_PLAN.md)
> - Incremental gameplay backlog (V01–V12, G01): [docs/GAMEPLAY_COMBAT_BACKLOG.md](GAMEPLAY_COMBAT_BACKLOG.md)

---

## 1. What Is the `Vehicle` Entity? (Core Architectural Contract)

In Wiel RTS, a **Vehicle** (`struct Vehicle` in `src/game/vehicles.rs`) is a **first-class, neutral, physical machine entity** that transports, protects, supplies, or arms live characters across one or more traversal domains (Land, Sea, Subsurface, Air, Space).

### 1.1 Six Invariant Rules of Every Vehicle

1. **Strictly Neutral Entity (No Intrinsic Faction)**
   - A `Vehicle` has **no intrinsic faction**. When empty (and unlinked), its allegiance is always **`Faction::Neutral`**.
   - Its active faction (`Vehicle::effective_faction()`) is **derived dynamically** from the faction of the live characters currently occupying it (or, for an unmanned military drone, the faction holding its active remote controller).
   - **Abandonment & Capture**: If enemies abandon a car, truck, tank, helicopter, airplane, or boat — or if its crew is killed/forced out — the vehicle immediately reverts to `Neutral` and can be boarded, driven, and captured by the player or allied squad. Conversely, enemy soldiers can board and crew abandoned neutral vehicles.
   - **No Mixed-Faction Crew**: While occupied by live units of one faction, opposing units cannot silently teleport into seats; they must eliminate, force out, or disable the crew first.

2. **No Autonomous Ghost Movement (Mandatory Live Operator — With Explicit UAV Exception)**
   - **A crewed vehicle NEVER moves on its own.** Accelerating, steering, hovering, taking off, sailing, or submerging strictly requires **at least one live operator** seated in a control station (`SeatRole::Driver`, `SeatRole::Pilot`, or `SeatRole::Helm`).
   - **RTS Orders Require an Operator**: Issuing a move, fly, hold, or orbit order (`Order`) only executes if a live operator occupies the control seat. If empty, ordering a squad to use the vehicle first dispatches a soldier to board the Driver/Pilot/Helm seat.
   - **Operator Loss**: If the Driver/Pilot/Helm is killed or leaves the seat (without a Copilot/AI pilot taking over), the vehicle coasts/drifts/descends physically under inertia, drag, and gravity.
   - **Unmanned Military Drone Exception**: Military UAVs (`VehicleKind::MilitaryDrone`) have **no human pilot seat inside**. Instead, they require an active **Remote Controller Box (`ItemKind::DroneController`)** held by a live operator (which starts stored inside the drone's own cargo/equipment inventory until picked up).

3. **Unified Direct-Control Combat (FPS-Like Controls)**
   - Every armed vehicle uses intuitive, FPS-consistent mouse-and-keyboard firing controls (`LMB` primary fire, `RMB` optics zoom / aim, `Q` / `Tab` weapon group switch between guns & missiles, `R` reload/ammo switch) with a clear diegetic reticle and turret alignment indicator (Section 5).

4. **Universal Vehicle Inventory (`Pack`)**
   - **Every vehicle has an inventory** (built on the zero-alloc `Pack` grid from `src/game/items.rs`), scaled by vehicle class — storing ammo, weapons, medical gear, repair kits, **parachutes**, and **drone controller boxes** (Section 6).

5. **Data-Driven Station, Seat & Interior System**
   - Every vehicle declares a static `SeatManifest` and optional `InteriorSpec` (walkable cabins, ramps, open doors, sling-load winch, fast-rope anchors).

6. **Zero-Allocation Hot Path & Engine Boundary**
   - All vehicle logic, seats, AI crewing, inventories, flight physics, and interior navigation live in **`wiel-rts`** (never in `wiel-engine`).
   - Fixed-capacity / pooled seat & inventory storage keeps per-frame heap allocations at zero (`game_p50 == 0`) and preserves `TOASTER` / `PHOTOREAL` parity.

---

## 2. Complete Vehicle Taxonomy & Master Roster

### 2.1 Land — Civilian & Utility Vehicles

| Vehicle | Status | Seats (Total) | Crew & Passenger Layout | Cargo Inventory | Key Capabilities |
|---|---|---|---|---|---|
| **Motorcycle** (`Motorcycle`) | Exists (upgrade) | **2** | 1 Driver + **1 Rear Pillion Passenger** | Small saddlebag | **Rear passenger aims & fires personal weapon**; motocross physics & airtime (`VEHICLE_PHYSICS_PLAN.md`) |
| **Sedan / Saloon / Taxi / Patrol Car** (`Car`) | Exists (upgrade) | **4** | 1 Driver + 3 Passengers | Trunk (medium) | Interactive doors/glass (`saloon.rs`), neutral street capture |
| **Hatchback** (`Hatchback`) | Exists (upgrade) | **4** | 1 Driver + 3 Passengers | Trunk (small-med) | Compact urban car |
| **SUV** (`Suv`) | Exists (upgrade) | **5** | 1 Driver + 4 Passengers | Rear cargo (med) | AWD light off-road |
| **Pickup Truck** (`Pickup`) | Exists (split) | **4–6** | 2 Cab + 2–4 Open Bed Riders | Bed cargo (large) | Rear bed riders can fire personal weapons |
| **Panel Van** (`PanelVan`) | Exists (upgrade) | **6** | 2 Cab + 4 Rear Cargo | Van cargo (large) | Utility transport |
| **Ambulance** (`Van`) | Exists (upgrade) | **6–7** | 1 Driver + 1 Cab Medic + 2 Rear Medics + 2–3 Stretchers | Medical bay | Medevac healing/bleed stabilization (`medevac.rs`) |
| **Fire Truck** (`FireTruck`) | Exists (split) | **6** | 1 Driver + 5 Crew | Equipment lockers | Heavy emergency utility (future water cannon) |
| **School Bus** (`SchoolBus`) | Exists (upgrade) | **16–20** | 1 Driver + 15–19 Passengers | Luggage rack | High-capacity civilian/troop transport |
| **City Bus** (`Bus`) | Exists (upgrade) | **24+** | 1 Driver + 23+ Passengers | Under-seat/bay | Maximum-capacity ground transport |
| **Tractor** (`Tractor`) | **NEW** | **1–2** | 1 Driver + 1 Optional Rear/Fender Rider | Tool crate | High low-end torque on mud/dirt/hills; towing/pushing disabled vehicles & light obstacles |
| **Bulldozer / Earthmover** (`Dozer`, `Earthmover`) | Exists (upgrade) | **1** | 1 Driver | Tool box | Tracked neutral steering, heavy pushing/rubble clearing |

### 2.2 Land — Military & Space-Surface Vehicles

| Vehicle | Status | Seats (Total) | Crew & Passenger Layout | Cargo Inventory | Key Capabilities |
|---|---|---|---|---|---|
| **Humvee** (`Humvee`) | Exists (upgrade) | **5** | 1 Driver + 1 Front + **1 Roof Turret Gunner** + 2 Rear | Rear ammo rack | Armed utility (`V01`); armored glass, direct-control roof MG |
| **Cargo Truck** (`Truck`) | Exists (upgrade) | **10–12** | 2 Cab + 8–10 Troop Bed | Large logistics bed | Bed troops can fire out; field resupply (`V10`) |
| **Armored APC** (`Apc`) | Exists (upgrade) | **10–12** | 1 Driver + **1 Turret Gunner** + 8–10 Troop Cabin | Squad ammo/gear | Armored troop carrier, direct-control autocannon |
| **Battle Tank** (`Tank`) | Exists (upgrade) | **4 Crew + 6 Riders (10)** | **1 Driver + 1 Main Cannon Gunner + 1 Commander/Roof Turret + 1 Loader** + **6 External Hull Riders** | Tank stowage bin | Full 4-station crew (Loader speeds reload) + exposed hull riders who shoot rifles & dismount fast |
| **1944 Medium Tank (Sherman)** (`MediumTank`) | Exists (upgrade) | **4 Crew + 6 Riders (10)** | **1 Driver + 1 Main Cannon Gunner + 1 Commander/Roof Turret + 1 Loader** + **6 External Hull Riders** | Tank stowage bin | Same 4-station crew + hull riders on `OMAHA BEACH` & custom maps |
| **Colony / Space Rover** (`Rover`) | Exists (upgrade) | **4** | 1 Driver + 1 Copilot/Scanner + 2 Rear | Expedition bay | Low-gravity / rough-terrain planetary exploration |

### 2.3 Air — Helicopters, Tiltrotors (VTOL), Fixed-Wing Planes & Military UAVs

| Vehicle | Status | Seats (Total) | Crew & Passenger Layout | Walkable / Special | Armament & Key Capabilities |
|---|---|---|---|---|---|
| **Little Bird** (`LittleBird`) | Exists (upgrade) | **6** | 1 Pilot + 1 Copilot + **4 External Skid Benches** | Exposed skids | External bench troops shoot rifles; optional nose minigun/rocket pods |
| **Black Hawk** (`BlackHawk`) | Exists (**major upgrade**) | **12–14** | 1 Pilot + 1 Copilot + **2 Lateral Door Gunners** + 8–10 Cabin | **Walkable cabin** + view to cockpit + **fast-rope** + **sling-load** | **1–2 realistic lateral door MGs (M134 / M240H)**; standing cabin fire; AI pilot hover/orbit while player walks inside |
| **V-22 Osprey (VTOL)** (`Osprey`) | Exists (**major upgrade**) | **18** | 1 Pilot + 1 Copilot + 16 Cargo Benches (or standing) | **Full walkable cabin + working rear ramp (`G`)** + **fast-rope** + **sling-load** + **paradrop** | Walk up ramp, stand/shoot in flight, sit on benches, walk into cockpit to pilot |
| **Chinook Heavy Helicopter** (`Chinook`) | **NEW** | **24+** | 1 Pilot + 1 Copilot + 2 Door/Ramp Gunners + 20 Cabin (or standing) | **Full walkable twin-rotor cabin + wide rear ramp** + **heavy sling-load** + **fast-rope** + **paradrop** | Heavy lift: carries light vehicles internally or **lifts tanks/trucks/boats/crates via twin sling ropes** |
| **2-Seat Light Airplane** (`LightPlane2`) | **NEW** | **2** | 1 Pilot + 1 Passenger | Cockpit interior view | Short-runway STOL scout/civilian prop plane (e.g., bush/trainer); full takeoff & landing |
| **8-Seat Utility Airplane** (`UtilityPlane8`) | **NEW** | **8** | 1 Pilot + 1 Copilot + 6 Cabin Seats | Interior cabin view + **paratrooper jump door** | Commuter / bush / skydiving transport; stores parachutes in cabin inventory |
| **VTOL Fighter Jet** (`FighterJet`) | Exists scripted (`jets.rs`) -> **Promote to Vehicle** | **1–2** | 1 Pilot (+ optional WSO in 2-seat variant) | Jet cockpit HUD + ejection parachute | VTOL + high-speed forward flight; direct-control **autocannon + air-to-air/ground missiles**; also answers Air Strikes |
| **AC-130 Gunship** (`Ac130`) | Exists cinematic (`assault.rs`) -> **Promote to Vehicle** | **5–8** | 1 Pilot + 1 Copilot + **Weapons Officer (25 mm / 40 mm / 105 mm)** + Cabin/Ramp Crew | **Walkable cargo bay + rear paradrop ramp** + **Thermal Gunner Station** | Orbits target zone (`Orbit` mode); thermal/NVG side-firing heavy artillery & rotary cannons |
| **Military UAV / Drone** (`MilitaryDrone`) | **NEW** | **0 (Unmanned)** | **Remote-piloted** via `ItemKind::DroneController` stored in its own inventory | Equipment bay inventory + sensor camera | Needs no human pilot inside; recon thermal/optical camera + guided missiles / light gun; `Orbit` / `Hold` loiter modes |

### 2.4 Sea & Subsurface — Boats, Submarines & Naval Warships

| Vehicle | Status | Seats (Total) | Crew & Passenger Layout | Walkable / View | Key Capabilities |
|---|---|---|---|---|---|
| **Assault Boat / Launch ("Lancha")** (`Boat`) | Exists (upgrade) | **9** | 1 Helm + 8 Standing/Seated Troops (+ optional bow MG) | Open helm + deck | Passengers fire personal weapons; 5-point wave riding |
| **Jet Ski** (`JetSki`) | Planned (`VEHICLE_PHYSICS_PLAN.md`) | **1–2** | 1 Rider (+ 1 Rear Passenger who can shoot) | Exposed rider | High-speed wave carving & jumping |
| **Submarine** (`Submarine`) | Planned (`DEEP_SEA_AND_SUBMARINE_PLAN.md`) | **2–6** | 1 Helm/Pilot + 1 Sonar/Weapons + 2–4 Crew | Dome cockpit / walkable conning room | 3D ballast dive/ascend, dual floodlights, active sonar, torpedoes |
| **Corvette** (`Corvette`) | **NEW** | **6–12** | 1 Helm/Bridge + 1 Main Deck Gun + 1–2 AA Turrets + Deck | **Walkable deck & bridge** | Fast multi-crew naval combatant |
| **Destroyer** (`Destroyer`) | **NEW** | **10–20** | 1 Helm/Bridge + 2 Main Turrets + 2 AA/CIWS + Missiles + Helipad | **Walkable main deck, helipad & bridge** | Heavy surface warship; supports helicopter landing on stern helipad |
| **Aircraft Carrier ("Portaaviones")** (`Carrier`) | Exists static (`carrier.rs`) -> **Staged Capital Ship** | **20+** | Bridge Helm + Flight Deck Ops + AA/CIWS Turrets + Hangar | **Walkable flight deck, island bridge & hangar** | Hosts parked & launching Fighter Jets and Helicopters (staged moving island) |

### 2.5 Space — Armed Spacecraft ("Naves Espaciales")

| Vehicle | Status | Seats (Total) | Crew & Passenger Layout | Walkable / View | Armament & Key Capabilities |
|---|---|---|---|---|---|
| **Marine Dropship** (`Dropship`) | Exists (upgrade) | **12** | 1 Pilot + 1 Copilot/Gunner + 10 Bench Seats (or standing) | **Full walkable cabin, cockpit & ramp** (`cabin.rs`) | 6-DoF space + atmospheric flight; **armed nose autocannon + switchable rocket/missile pods** |
| **Space Fighter / Interceptor** (`SpaceFighter`) | **NEW** | **1** | 1 Pilot | Space cockpit HUD | High-agility 6-DoF craft (`SpaceFleet`); **rapid cannons/lasers + lock-on missiles** |
| **Space Shuttle / Gunship** (`SpaceShuttle`) | **NEW** | **6–12** | Pilot + Copilot + Turret Gunners + Walkable Bay/Airlock | **Walkable cabin & cockpit** | Multi-crew orbital/atmospheric armed transport |
| **Capital Starship** (`Starship`) | Exists static (`starship.rs`) -> **Staged** | **20+** | Bridge + Hangar + Turrets | Walkable corridors, bridge & hangar | Orbital carrier launching Dropships & Space Fighters |

---

## 3. Unified Seat & Station System ("Sistema de Sillas")

### 3.1 Core Data Model (`src/game/vehicles/seats.rs`)

Replace the current flat `seats: &'static [Vec3]` + single `driving: Option<usize>` model with a typed, zero-allocation station manifest:

```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SeatRole {
    Driver,
    Pilot,
    Helm,
    Copilot,
    /// Aims and fires weapon mount `u8` (tank cannon, roof MG, Black Hawk door gun, AC-130 battery, naval turret).
    Gunner(u8),
    /// Commander cupola / optics; may also control a roof MG mount (`Option<u8>`).
    Commander(Option<u8>),
    /// Active ammunition loader for heavy mount `u8` (e.g., tank main cannon).
    Loader(u8),
    Passenger,
    /// External seat (tank hull riders, pickup bed, Little Bird skids, tractor fender).
    ExternalRider,
    /// Wounded / medevac stretcher slot (ambulance, medevac helicopter).
    Stretcher,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SeatExposure { Armored, Enclosed, Partial, Exposed }

#[derive(Copy, Clone, Debug)]
pub struct SeatSpec {
    pub label: &'static str,
    pub role: SeatRole,
    pub local_pos: Vec3,
    pub local_yaw: f32,
    pub eye_offset: Vec3,
    pub exposure: SeatExposure,
    pub can_fire_personal: bool,
    pub aim_arc: (f32, f32),
    pub internal_access: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Occupant { Player, Ally(u16), Enemy(u16) }
```

- **Zero-Alloc `SeatPool`**: A flat fixed-capacity pool inside `VehicleManager` indexed by `(seat_start: u16, seat_count: u8)` per `Vehicle`, so a Motorcycle uses 2 slots and a Bus/Chinook uses 24 slots with zero per-frame heap allocation.

### 3.2 Seat Switching, Tank Crew & Motorcycle Pillion

- **Seat Switching (`1`–`9` / `F1`–`F9` + Cycle Key)**:
  - Instant switch between connected interior stations (`internal_access == true`); if an allied AI soldier sits in the target chair, player and ally **swap seats** cleanly.
  - When the player switches from Driver/Pilot to Gunner or walks into the cabin, an allied crewman aboard can automatically take the Driver/Pilot seat (or hold the current `Hold`/`Orbit` mode).
- **Battle Tank & 1944 Medium Tank (4 Crew + 6 External Riders)**:
  1. **Driver**: Hull driving + neutral pivot steering + driver visor view.
  2. **Main Cannon Gunner**: Main turret + coaxial MG + gunner optics.
  3. **Commander / Roof Turret**: Cupola/roof HMG + 360° spotting view.
  4. **Loader**: Manned = **`1.0×` reload speed** (`4–5 s`); unmanned = **`1.65×` self-load penalty** (`6.6–8.25 s`) with HUD `NO LOADER — SLOW RELOAD` indicator.
  5. **6 External Hull Riders**: Seated on the engine deck/hull sides, exposed to fire, able to shoot personal rifles and dismount rapidly.
- **Motorcycle (2 Seats + Rear Shooting)**:
  - Driver + Rear Pillion (`can_fire_personal: true`, `~270°` firing arc) — rear passenger can aim and shoot while moving!

---

## 4. Walkable Interiors, Helicopter Ops (Fast-Rope & Sling-Load) & Parachutes

### 4.1 Generalized `InteriorSpec` (Dropship, V-22 Osprey, Black Hawk, Chinook, AC-130, Warships)

Generalize `src/game/cabin.rs` from Dropship-only to a data-driven `InteriorSpec`:
- **V-22 Osprey (VTOL)**: Open/close rear ramp (`G`), walk up ramp, stand anywhere in cargo bay (even in flight with `steady` stabilization), **aim and fire personal weapons while standing**, sit on any of 16 benches, or walk forward into the pilot/copilot cockpit.
- **Black Hawk**: Open side doors, walkable/visible cabin looking into the cockpit, **1–2 lateral door machine guns** (M134/M240H), standing cabin shooting out the open doors, and AI pilot holding hover/orbit while player moves inside.
- **Chinook (`VehicleKind::Chinook`)**: Wide twin-rotor walkable bay + rear ramp, 20+ seats or standing room, door/ramp guns, and heavy cargo/vehicle bay.
- **Pilot-Held Flight**: Leaving an allied Pilot in Seat 0 with `Hold` (hover) or `Orbit` (circle) lets the player stand up, walk through the cabin, man a door gun, shoot their rifle out the side/ramp, deploy a rope, or jump out with a parachute while the helicopter keeps flying!

### 4.2 Helicopter Fast-Roping (Rappelling)
- **Trigger**: When a compatible helicopter (`BlackHawk`, `Osprey`, `Chinook`) hovers at `5–30 m` over terrain or a rooftop, the player or command-view order can trigger **Deploy Fast-Ropes (`H` / radial order)**.
- **Behavior**:
  - Visual taut rope mesh drops from side doors / rear ramp to the ground (`terrain_height` or building roof via `World::trace`).
  - Squadmates slide smoothly down the rope (`~6.5 m/s`) one by one, detach cleanly on touchdown, and immediately fan out into cover.
  - The player can also grab a deployed rope (`E` at door/ramp) to fast-rope down directly in first/third person.
  - Ropes retract automatically when clear or when the pilot climbs/moves off.

### 4.3 Helicopter Sling-Load / Winch Ropes (Vehicles, Crates & Personnel)
- **Compatible Aircraft**: `BlackHawk` (light crates, personnel hoist, light cars/motorcycles), `Osprey` (medium vehicles like Humvee/Tractor/Boat & crates), `Chinook` (heavy lift: APC, Truck, Tank, Boat, multi-crate pallets).
- **Mechanics**:
  - Deploy winch cable (`L` / radial menu) while hovering `4–18 m` above a target `Vehicle`, loose cargo crate (`world/loose.rs`), or wounded/allied soldier (hoist rescue).
  - Cable latches onto the target's tow/hoist anchor (`SlingLoad { target, rope_len, swing_vel }`).
  - Simple damped pendulum physics swings the suspended load realistically under helicopter acceleration and turns, affecting helicopter agility/climb rate according to cargo weight (`kilos()`).
  - Release (`L`) smoothly sets the vehicle/crate down once within `2 m` of ground (or drops it mid-air if emergency-released!).

### 4.4 Parachutes & Airborne Drops (`ItemKind::Parachute`)
- **Item & Storage**: Add `ItemKind::Parachute` to `src/game/items.rs` (wearable back slot or stored in any aircraft's vehicle inventory so troops can grab one before jumping). Reuses existing `MeshId::Parachute` (`src/game/assault.rs`).
- **Jump & Descent Flow**:
  - Any unit carrying a parachute can exit/jump from a flying aircraft (`Osprey`, `Chinook`, `BlackHawk`, `UtilityPlane8`, `Ac130`, `Dropship`, or `FighterJet` ejection).
  - **Freefall** -> press `Space` (or automatic safe-altitude opening at `~45 m` for AI squadmates) to deploy canopy.
  - **Steerable Canopy**: `W`/`S` pitch/forward glide speed, `A`/`D` turn canopy, smooth flare on landing, canopy detaches/fades on ground contact so the soldier enters combat immediately.

---

## 5. Unified Direct-Control Vehicle Weapons (FPS-Like Controls)

Today, players in direct control of ground vehicles like the Tank or APC have no clear FPS-style firing loop. Every armed vehicle will share one **consistent, intuitive control scheme** (`src/game/vehicles/weapons.rs`):

| Input | Action in Armed Vehicle (Direct Control) |
|---|---|
| **Mouse Move** | Aims active turret / gimbal / nose sight smoothly (with a **two-part reticle**: crisp mouse aim dot + physical barrel/turret alignment ring so you see turret traverse lag!) |
| **Left Click (`LMB`)** | **Fire Primary Weapon** (Tank main cannon, APC autocannon, Humvee/Black Hawk MG, Jet/Spacecraft cannon, AC-130 active cannon) |
| **Right Click (`RMB`)** | **Aim / Zoom Optics** (Gunner sight, AC-130 thermal/NVG zoom, Jet HUD zoom) — or hold for coaxial MG when configured |
| **`Q` / Mouse Wheel** | **Cycle Weapon Group** (e.g., `CANNON (BULLETS)` <-> `MISSILES / ROCKETS` on Jets, Spacecraft, Attack Helis; `25mm` <-> `40mm` <-> `105mm` on AC-130; `MAIN SHELL` <-> `COAX MG` on Tanks) |
| **`Space` / `MMB`** | Quick-fire Secondary Weapon (e.g., Tank coaxial MG while main cannon reloads, or quick missile launch) |
| **`R`** | Manual reload / cycle ammo type (e.g., `HE` / `AP` / `SMOKE` on Tanks) |
| **`1`–`9`** | Switch crew seat (Driver / Main Gunner / Roof Turret / Loader / Passenger) |

- **Diegetic Combat HUD Bar**: Whenever the player is in an armed seat (or driving a single-operator armed vehicle like a Jet, Spacecraft, or solo-crewed Tank), a clean bottom-center HUD strip shows:
  - Active weapon + remaining ammo + reload progress bar (highlighting `LOADER ACTIVE` vs `SLOW RELOAD`).
  - Concise keybind hints (`LMB FIRE | RMB ZOOM | Q WEAPON | 1-4 SEATS`).
  - Works identically in **Driver+Solo mode** (if the player is alone in a tank or jet, they can still aim/fire or switch seats seamlessly) and **Multi-Crew mode**.

---

## 6. Universal Vehicle Inventory & Unmanned Military Drone

### 6.1 Universal Vehicle Inventory (`src/game/vehicles/cargo.rs`)
- **Every `Vehicle` has an inventory** using `Pack` (zero-alloc grid from `src/game/items.rs`) sized by vehicle class:
  - **Motorcycle / Jet Ski / Tractor**: Small utility pack (`4×3` — ammo, medkit, repair kit).
  - **Cars / SUVs / Humvee / Fighter Jet**: Medium trunk/bay (`6×4` — rifles, ammo, jerry can, repair kit, parachute).
  - **Ambulance**: Medical locker (`6×5` — pre-stocked with bandages, medkits, infection treatments).
  - **Truck / APC / Bus / Black Hawk / 8-Seat Plane**: Large cargo bay (`8×6` — squad resupply, parachutes, heavy weapons, C4).
  - **V-22 Osprey / Chinook / AC-130 / Dropship / Warships**: Heavy cargo hold (`10×8` — full platoon equipment, parachutes, rockets).
  - **Military Drone**: Equipment bay (`4×3`) containing its **`ItemKind::DroneController`** box plus modular payload/battery.
- **Interaction**: Press `I` while seated/standing inside a vehicle (or standing beside its trunk/ramp and pressing `E -> INVENTORY`) to open the split **Player Backpack <-> Vehicle Cargo** screen in `bag.rs`. Squadmates can also be ordered to resupply ammo/meds/parachutes from a vehicle's inventory.

### 6.2 Military UAV / Tactical Drone (`VehicleKind::MilitaryDrone`)
- **No Human Pilot Inside**: Explicitly unmanned; cannot be boarded by a person.
- **Controller Box Workflow**:
  - Spawns with a **`Drone Controller Box` (`ItemKind::DroneController(vehicle_id)`)** inside the drone's own equipment inventory (and/or in the spawning player's pack).
  - Whoever grabs that controller box and activates it (`U` / inventory use / hotbar) links directly into the drone's optical/thermal camera and flight/weapon controls (`LMB` gun/missile, `RMB` thermal zoom, `Hold`/`Orbit` loiter).
  - If the controller box is dropped on the ground or looted from a fallen enemy, the new holder takes control of the drone!

---

## 7. Airplane Gameplay, Takeoff/Landing System & Tactical Air Strikes

### 7.1 Fun, Accessible Fixed-Wing Flight Model (`src/game/vehicles/flight.rs`)
Applies to **2-Seat Light Plane**, **8-Seat Utility Plane**, **Fighter Jet** (in forward cruise), **AC-130**, **Military Drone**, and atmospheric **Spacecraft**:
- **Aerodynamic Forces**:
  - **Thrust** (`W`/`S` throttle `0..100%` + `Shift` afterburner on jets).
  - **Lift**: Proportional to `airspeed^2 * wing_area * angle_of_attack * flap_bonus`; below `V_stall`, nose gently drops to recover airspeed rather than spinning uncontrollably.
  - **Control Surfaces**: Pitch (`Mouse Y` or `Up/Down`), Roll (`A`/`D` or `Mouse X`), Yaw Rudder (`Q`/`E` or auto-coordinated turn assist).
  - **Dual Control Mode Toggle**: **Mouse-Aim Assisted** (default — point where you want to fly, flight computer banks and pitches smoothly) vs. **Manual Stick** (direct pitch/roll/rudder for sim feel).

### 7.2 Takeoff & Landing System
- **Landing Gear (`G`) & Flaps (`F`)**:
  - Retractable gear on Fighter Jets, AC-130, 8-Seat Plane, Military Drone (fixed gear on 2-Seat bush plane).
  - Flaps increase lift and drag for slower, safer takeoff and landing speeds.
- **Takeoff Sequence**:
  1. Start on runway/airstrip with gear down and parking brake released.
  2. Throttle up (`W`) -> aircraft accelerates on wheels (`roll_on` ground steering with nosewheel rudder).
  3. Reach `V_rotate` (HUD airspeed marker turns green: `ROTATE`) -> pitch up smoothly -> liftoff!
  4. Press `G` to retract landing gear once airborne.
- **Landing Sequence**:
  1. Approach runway -> press `G` (gear down) and `F` (landing flaps).
  2. HUD displays a simple **Runway Glide-Path Box / Alignment Indicator** showing altitude and speed window (`APPROACH OK` / `TOO FAST` / `GEAR UP!`).
  3. Flare nose slightly just before touchdown -> main wheels contact runway with suspension compression & tire smoke -> hold `S` / `Space` (airbrake + wheel brakes) to roll to a smooth stop.
- **VTOL Aircraft (`FighterJet`, `Osprey`, `Dropship`)**: Can perform both conventional runway takeoff/landing AND vertical VTOL hover takeoff/landing.

### 7.3 Tactical Air Strike Call-In System (`src/game/airstrike.rs`)
- **Dedicated Air Strike Button / Keybind (`B` or Command-View / Radial `J` -> `AIR STRIKE`)**:
  - Aim at any ground point (in FPS/TPS via laser designator or in Command View via click-and-drag to set the **attack heading vector**!).
  - **Two Strike Modes**:
    1. **Gun Strafing Run (`STRAFE`)**: Incoming Fighter Jet dives along the chosen vector, unleashing a dense high-velocity autocannon burst with tracers, ground dust impacts, and sonic flyby audio.
    2. **Missile / Bomb Barrage (`MISSILE BARRAGE`)**: Fighter Jet(s) fire a salvo of air-to-ground missiles/bombs saturating the designated zone with high-explosive blasts and craters (`soil.rs`).
  - Uses existing `jets.rs` + `ordnance.rs`, finite call-in cooldown/charges, radio confirmation, and visual target smoke/marker so allies know to stay clear.

---

## 8. Dedicated Crew Models & Vehicle AI Loiter/Orbit Modes

### 8.1 Dedicated Crew Models (`src/game/soldier.rs`, `src/game/models/soldier.rs`)
Add three distinct crew outfits/models alongside existing Marines/Officers/Civilians:
1. **Tank Crewman (`Outfit::TankCrew`)**: Padded CVC tanker helmet with comms headset, dust goggles, dark olive/tan fire-resistant coveralls.
2. **Helicopter Pilot (`Outfit::HeliPilot`)**: Flight helmet with dark tinted visor, flight suit, tactical survival vest & harness.
3. **Jet / Airplane Pilot (`Outfit::JetPilot`)**: High-altitude flight helmet with oxygen mask/hose, G-suit, flight patches.
- **Auto-Spawned Crew**: When a military vehicle (Tank, Medium Tank, Black Hawk, Osprey, Chinook, Little Bird, Fighter Jet, AC-130, Corvette, Destroyer) is spawned in combat or placed in the editor with `CREWED` enabled (default for combat spawns; editor offers `CREWED / EMPTY` toggle), it automatically spawns with its matching pilot/tanker crewman(s) seated inside! If they exit or die, the vehicle becomes neutral as always.

### 8.2 Vehicle AI Behavior Modes (`Hold` / `Orbit` / `MoveTo` / `Follow`)
Every crewed vehicle (air, ground, naval, space, and linked Military Drone) supports explicit selectable AI modes via the HUD / Command View:
- **`Hold` (Stay Still / Hover)**: Ground vehicles brake and hold position; helicopters hover rock-steady over the current spot (enabling fast-roping, sling-loading, and standing cabin fire).
- **`Orbit` (Circle Zone)**: Aircraft (**AC-130**, **Black Hawk**, **Osprey**, **Fighter Jet**, **Military Drone**) and naval warships circle a target center at a chosen radius and altitude — keeping side guns (AC-130 batteries, Black Hawk door MGs) continuously trained on the target!
- **`MoveTo` / `Follow` / `Land`**: Transit to waypoint, escort player/squad, or land at designated pad/runway.

---

## 9. Dedicated Large Combined-Arms Test Map (`AIRFIELD RANGE`)

Create a new large proving-ground map (`MapId::AirfieldRange`, name `AIRFIELD RANGE` / `COMBINED ARMS RANGE`, **`2.6 × 2.6 km`**) specifically designed to test and play with every vehicle domain and mechanic in one unified sandbox:

1. **Main Airbase & Long Runway (`900 m × 45 m`)**:
   - Paved runway with approach markings, taxiways, open hangars, and control tower.
   - Parked lineup: **2-Seat Light Plane**, **8-Seat Utility Plane**, **Fighter Jet**, **AC-130 Gunship**, and **Military Drone** (with its controller box in its inventory).
2. **Helipad Apron & Sling-Load / Fast-Rope Yard**:
   - Four marked helipads with **Little Bird**, **Black Hawk** (with lateral door MGs), **V-22 Osprey**, and **Chinook**.
   - Practice sling-load cargo crates, towable vehicles, and a 3-story rooftop fast-rope/paradrop tower.
3. **Armored, Civilian & Off-Road Proving Course**:
   - Motor pool with **Battle Tank**, **1944 Medium Tank**, **APC**, **Humvee**, **Tractor**, **Motorcycles**, **Cars**, **Ambulance**, **School Bus**, and **City Bus**.
   - Mud pit, steep hill climb, motocross dirt jumps, and live enemy infantry + empty/crewed target vehicle ranges (to test FPS-style vehicle firing, tank loaders, and capturing enemy-abandoned vehicles).
4. **Naval Harbor & Open Sea Basin**:
   - Pier, boat ramp, and deep-water channel opening to the sea with **Assault Boat**, **Jet Ski**, **Submarine**, **Corvette**, **Destroyer**, and **Aircraft Carrier** offshore.
5. **High-Altitude / Launch Pad Zone**:
   - Launch pad with **Marine Dropship** and **Armed Space Fighter** to test armed spacecraft, atmospheric climb, and paradrops.

---

## 10. Sequenced Implementation Roadmap

Each phase is an independently testable slice with headless verification and CI coverage:

### Phase 1 — Core Entity Contract, Neutrality, Seats, Universal Inventory & FPS-Style Controls
- Implement `SeatRole`, `SeatSpec`, `Occupant`, and zero-alloc `SeatPool` (`src/game/vehicles/seats.rs`).
- Enforce **Mandatory Live Operator** (no ghost movement) and **`Faction::Neutral` + enemy abandonment capture**.
- Implement **Universal Vehicle Inventory** (`Pack` per vehicle + `bag.rs` transfer UI).
- Implement **Unified Direct-Control FPS-Style Vehicle Weapons** (`LMB` fire, `RMB` optics zoom, `Q` weapon group switch, `R` reload, turret lag reticle + HUD bar) so Tanks, APCs, Humvees, and Dropships fire intuitively right away.
- Add **Vehicle AI `Hold` / `Orbit` modes** and **Crew Outfits** (`TankCrew`, `HeliPilot`, `JetPilot`) with optional auto-spawned crew.
- Update realistic capacities: Cars (4), SUVs (5), Ambulances (6–7), Trucks (10–12), School Bus (16–20), City Bus (24+).

### Phase 2 — Walkable Interiors (V-22 Osprey, Black Hawk, Chinook) + Helicopter Ops
- Generalize `cabin.rs` to data-driven `InteriorSpec`.
- Upgrade **V-22 Osprey** with working rear ramp (`G`), walkable cargo bay, standing-in-flight shooting, 16 benches, and walk-in cockpit.
- Upgrade **Black Hawk** with walkable/visible cabin, **1–2 lateral door machine guns**, and pilot-held hover/orbit.
- Add **Chinook (`VehicleKind::Chinook`)** heavy twin-rotor walkable transport.
- Implement **Fast-Roping** (troops & player rappelling from hovering helis) and **Sling-Load / Winch Ropes** (lifting vehicles, crates, and personnel).

### Phase 3 — Multi-Crew Tanks (4 Stations + Hull Riders), Shooting Motorcycles & Tractor
- Wire 4 interior Tank/Sherman stations (**Driver**, **Main Cannon Gunner**, **Commander / Roof Turret**, **Loader** with `1.0×` vs `1.65×` reload) + **6 External Hull Riders**.
- Enable **Motorcycle rear pillion shooting** (`2 seats`).
- Build and integrate **`VehicleKind::Tractor`** (model, high-torque mud/hill physics, 1 driver + 1 rider, editor & bilingual search).

### Phase 4 — Airplane Flight Model, Takeoff/Landing, New Planes, Parachutes & Air Strikes
- Implement fixed-wing aerodynamics + **Takeoff & Landing** system (gear `G`, flaps `F`, runway glide-path HUD, mouse-aim assist + manual stick).
- Add **2-Seat Light Airplane** (`LightPlane2`), **8-Seat Utility Airplane** (`UtilityPlane8`), and promote **VTOL Fighter Jet** (`FighterJet`) to a crewed armed vehicle (cannons + missiles).
- Implement **`ItemKind::Parachute`** (stored in inventories/packs, jumping from any aircraft, steerable canopy).
- Implement **Tactical Air Strike Call-In (`Strafe` + `Missile Barrage`)** button and targeting workflow.

### Phase 5 — AC-130 Gunship, Unmanned Military Drone & Armed Spacecraft
- Promote **AC-130 Gunship** (`VehicleKind::Ac130`) with `Orbit` mode, walkable bay/ramp, and thermal 25 mm / 40 mm / 105 mm weapons station.
- Add **Military UAV / Drone** (`VehicleKind::MilitaryDrone`) with zero human seats and **`ItemKind::DroneController`** box inside its inventory.
- Add/upgrade **Armed Spacecraft** (**Dropship** cannon + missiles, **Space Fighter**, **Space Shuttle**) with unified direct-control guns & missiles.

### Phase 6 — Large Combined-Arms Test Map (`AIRFIELD RANGE`)
- Build `MapId::AirfieldRange` (`2.6 × 2.6 km`) with 900 m runway, hangars, helipads, sling-load yard, off-road/armored course, enemy target range, harbor/sea basin, and launch pad.

### Phase 7 — Naval Fleet & Capital Ships
- Integrate **Submarine** (`DEEP_SEA_AND_SUBMARINE_PLAN.md`), **Corvette**, and **Destroyer** (walkable decks/bridges, manned turrets, stern helipad) into the unified vehicle system.
- Staged evolution of **Aircraft Carrier** and **Capital Starship** (Stage 1: interactive bridge/AA/hangar -> Stage 2: moving local-frame physics island).

---

## 11. Acceptance & Verification Standards

Every phase must pass before merging:
- `cargo check --all-targets` with 0 warnings.
- Zero per-frame heap allocations in vehicle/seat/inventory updates (`game_p50 == 0`).
- Deterministic unit tests covering: operator-required movement lock, neutrality & capture, loader reload speed, seat switching, FPS weapon firing, parachute deploy, fast-rope/sling-load attachment, and takeoff/landing state transitions.
- Headless GPU tours in both `TOASTER` and `HIGH` presets (`--headless --script ... --exit-after-script --maps EMPTY_FOLDER`) plus full parallel GitHub Actions CI.
