# Vehicle Driving Physics, Motocross & Jet Ski Plan

> **Scope**: Upgrade ground vehicles and watercraft from 1D kinematic driving to responsive, fun, terrain-aware arcade-sim physics (drifting, weight/hill-climb, suspension, jumps/airtime, motocross motorcycles, tank neutral steering, wave-riding boats, and a new Jet Ski).

---

## 1. Current Baseline Audit (`src/game/vehicles.rs`, `vehicles/wheels.rs`, `vehicles/rollover.rs`)

- **Kinematics**: `roll_on()` projects velocity strictly along `ahead` (1D scalar `along`) — **no 2D lateral slip or drifting**.
- **Vertical Motion**: `pos.y` is exponentially eased onto `world.road()` (`vel.y = 0` unless tumbling in `rollover.rs`) — **no jumps, ramps, airtime, or suspension compression**.
- **Traction**: `GroundSurface::traction` exists in `harm.rs` for infantry, but vehicles ignore it completely (ice, mud, sand, and asphalt have identical grip).
- **Weight (`kilos()`)**: Defined (`250 kg` motorcycle → `60,000 kg` tank), used for rollover righting and ice breaking, but **not** for hill-climb torque or acceleration.
- **Tanks**: Use the same forward-motion steering as cars — cannot pivot/neutral-steer in place.
- **Watercraft**: Only `VehicleKind::Boat` exists; wave riding (`ride_waves_5pt`) is only active on non-custom maps (custom-map boats stay flat). **No Jet Ski exists.**

---

## 2. Core Ground Vehicle Physics Upgrade (`vehicles/wheels.rs`)

### 2.1 2D Velocity, Lateral Grip & Drifting
- Replace scalar `along` with full 3D velocity `vel: Vec3` (decomposed into `v_fwd` and `v_lat` in vehicle-local XZ):
  - Compute lateral slip angle `alpha = atan2(v_lat, abs(v_fwd) + 0.5)`.
  - Apply cornering force `F_lat = -clamp(alpha * corner_stiffness, -max_lat_grip, max_lat_grip) * surface_traction`.
  - **Rollover Coupling (`vehicles/rollover.rs`)**: drive lateral rollover G-load from actual `F_lat * surface_traction` instead of steering + speed alone (`TURN_STRAIN`), so high-grip asphalt rolls tall SUVs while low-grip ice/mud produces slides and spinouts rather than unrealistic flips.
  - **Handbrake (`Space`)**: temporarily reduces rear lateral grip (`0.35×`), initiating controlled **drifting** with counter-steering stability assist, tire skid decals, and wheel smoke particles!

### 2.2 Terrain-Dependent Traction & Drag
Sample `world.surface_at(pos)` (`GroundSurface`) under the wheels:

| Surface | Traction Mult | Rolling Drag | Off-Road AWD Bonus |
| --- | --- | --- | --- |
| Asphalt / Concrete | `1.00` | `1.00` | — |
| Dirt / Grass | `0.78` | `1.15` | Pickup/SUV/Humvee `+0.14` |
| Gravel | `0.72` | `1.18` | Pickup/SUV/Humvee `+0.15` |
| Sand | `0.62` | `1.35` | Humvee/Rover/Tank `+0.22` |
| Mud | `0.48` | `1.55` | Tank/APC/Humvee `+0.30` |
| Snow | `0.42` | `1.30` | Tank/APC/Humvee `+0.25` |
| Ice | `0.18` | `0.85` | Studded/Tracked `+0.18` |

### 2.3 Weight, Power-to-Weight & Hill Climbing
- Add per-`VehicleKind` `DriveSpec { engine_force, max_speed, grip, drift_factor, suspension_k, suspension_d, air_control, awd, tracked }`.
- Slope gravity projection along `ahead`: `a_slope = -GRAVITY * sin(pitch)`.
- Heavy vehicles (`Truck` 11 t, `Bus` 12 t, `Tank` 60 t) visibly **lose speed on steep uphill climbs** and accelerate downhill, while high-torque AWD vehicles (`Humvee`, `Pickup`, `SUV`, `Rover`) hold traction on steep dirt/mud inclines.

### 2.4 4-Point Suspension, Jumps & Airtime
- Track `grounded: bool` and `vel.y: f32`:
  - When ground drops away faster than gravity (`v_fwd * tan(slope_drop)` over a hill crest or ramp), the vehicle **launches cleanly into the air** (`grounded = false`) preserving its 3D velocity vector!
  - While airborne: gravity integrates `vel.y -= 9.81 * dt`; angular momentum carries pitch/roll; landing compresses visual suspension (`suspension_offset`) with spring-damper bounce, dust burst, and impact sound/damage on hard landings.

---

## 3. Specialized Vehicle Classes

### 3.1 Motocross Motorcycle (`VehicleKind::Motorcycle`)
- High power-to-weight (`250 kg`), snappy wheelie torque on hard launch (`Shift` / throttle), and long suspension travel.
- **Motocross Airtime**: launching off dunes/hills gives generous airtime with **mid-air pitch (`W`/`S`) and lean/whip (`A`/`D`) control**! Clean level landings preserve momentum; nose-heavy crashes trigger rider tumble (`thrown.rs`).
- Dynamic body lean into corners + dirt roost particles on gravel/sand/mud.

### 3.2 Pickups, SUVs, Cars & Trucks
- **Sedans / Sports / Police**: crisp asphalt cornering, playful handbrake drift, struggle in deep mud/sand.
- **Pickup / SUV / Humvee**: higher ride height, softer off-road suspension, AWD traction multiplier on dirt/mud/snow.
- **Truck / Bus**: high inertia, wide turning radius, heavy hill-climb drag, dramatic body roll.

### 3.3 Tanks & Tracked Vehicles (`Tank`, `MediumTank`, `Apc`, `Dozer`)
- **Neutral / Pivot Steering**: pressing `A`/`D` at low speed rotates the hull in place by driving left/right tracks in opposite directions!
- Superior mud/snow/slope traction (`+0.25..0.30`), crushing momentum, minimal lateral slip except on sheer ice.

---

## 4. Boats & New Jet Ski (`VehicleKind::JetSki`)

### 4.1 Boat Upgrades (`vehicles.rs::sail`)
- Enable 5-point wave riding (`ride_waves_5pt`) on **custom maps** as well as `OPEN SEA` / `OMAHA BEACH` (sampling `Plan::sea(time)` or local lake level).
- Add speed-dependent bow planing lift, banking into turns, throttle wake scaling (`water_contact.rs`), and wave-crest hopping at full speed.

### 4.2 New Vehicle: Jet Ski (`VehicleKind::JetSki`)
- **Model (`src/game/models/vehicles.rs`)**: compact sculpted personal watercraft (`2.9 m × 1.1 m`), handlebars, seat, jet nozzle, vibrant livery, exposed standing/leaning rider (`shows_driver = true`).
- **Physics**:
  - Top speed `32 m/s`, razor-sharp jet-thrust carving (`turn = 2.6`), aggressive inward banking (`up to 38°`).
  - **Wave Jumping**: hitting wave crests at speed launches the jet ski airborne (`vel.y` + mid-air pitch control) with splash impact rings (`water_contact::impact`) and spray on landing!
  - Shallow draft (`0.22 m`) so it can weave into coastal shallows and custom-map lakes.
- **Editor & Search**: add `kind("jetski", "JET SKI", What::Ride(VehicleKind::JetSki))` under `UNITS -> VEHICLES` with keywords `["jetski", "watercraft", "moto de agua", "boat", "sea", "water"]`.

---

## 5. Sequenced Rollout

1. **Phase 1 (Core 2D Grip, Terrain Traction & Weight/Slope)**: Upgrade `vehicles/wheels.rs` with 2D velocity, `GroundSurface::traction`, handbrake drift, and `kilos()` hill-climb torque.
2. **Phase 2 (Suspension, Jumps & Motocross)**: Add `vel.y` airborne state, crest launch, landing suspension bounce, and motocross mid-air pitch/lean + tank neutral steering.
3. **Phase 3 (Jet Ski & Wave-Riding Boats)**: Add `VehicleKind::JetSki` model + physics, enable custom-map wave riding for boats/jet skis, and add a `sandbox/vehicle_physics_tour.txt` test route.
