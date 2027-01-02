# Universal Swimming, Diving & Squad/NPC Water Traversal Plan

> **Scope**: Make **all water swimmable** across every map (including jumping off the aircraft carrier in `OPEN SEA`), add full swimming and diving mechanics with animations for the player, squad followers, and NPCs, and give AI autonomous oxygen management so underwater units surface automatically before drowning.

---

## 1. Current Baseline Audit

- **Player (`src/game/player.rs::swim`)**: Swimming & diving (`Space` ascend, `Ctrl` descend, `2.8 m/s`, underwater fog, oxygen bar in `harm.rs`) currently work **ONLY on `MapId::Custom`** (`world.made.is_some()`). On `Carrier`, `Fortress`, `Normandy`, `BigCity`, `WaterLab`, `HiveWorld`, and `Chimera`, `resolve_circle()` blocks entry into deep water.
- **Allies & Enemies (`allies.rs`, `squad.rs`, `zombie.rs`)**: Cannot swim or dive; `nav` and `walkable()` treat water as impassable.
- **Animations**: `player.swim()` currently forces `Stance::Standing` (no surface stroke or underwater dive animation).
- **Beach NPCs (`beach.rs`)**: Isolated decorative swimming on `BigCity` beach only.

---

## 2. Unified Water Query API (`src/game/world.rs`)

Create a single, map-agnostic water query used by player, squad, NPCs, ragdolls, and camera:

```rust
pub struct WaterSample {
    pub surface_y: f32,      // world elevation including wave height if applicable
    pub bed_y: f32,          // terrain/seabed height beneath
    pub depth: f32,          // (surface_y - bed_y).max(0.0)
    pub palette: water::Palette,
    pub swimmable: bool,     // false only for lava/acid/frozen-solid ice
}

impl World {
    pub fn water_sample(&self, xz: Vec2, time: f32) -> Option<WaterSample>;
}
```

- **Coverage**:
  - `MapId::Custom`: checks `made.plan.water` local bodies first, then global sea (`y = 0` + `Plan::sea(time)` wave offset).
  - `MapId::Carrier` (`OPEN SEA`), `Fortress`, `Normandy`, `BigCity`, `EmptyCity`, `WaterLab`: global sea at `y = 0.0` (+ wave height), `bed_y = terrain_height(x, z)`.
  - `MapId::SnowTown`: open ice holes (`soil.ice`) are swimmable (with cold/hypothermia exposure); intact ice plates remain walkable.
  - `MapId::Chimera` / `Amoeba`: lake surface at `y = 0.0`.
- **Jumping Off the Aircraft Carrier (`MapId::Carrier`)**:
  - Remove invisible deck-edge clamp for the player when jumping/stepping off the flight deck; trigger a controlled fall (`vel.y` under gravity) → splash impact (`water_contact::impact`) + dive momentum (`depth ~ 1.8 m`) → smooth transition into `SwimDive` / `SwimSurface`!
  - Add deck-side ladder/climb-out points and boat boarding (`E`) from the water so a swimming player can climb back onto boats or piers.

---

## 3. Player Swimming & Diving Mechanics

- **Entry & Thresholds**:
  - `depth < 0.75 m`: normal walking/wading (`Status::wade`, slow drag + water footsteps).
  - `depth >= 1.05 m` and `feet_y < surface_y - 0.65`: enter `SwimState::Surface`.
  - Pressing `Ctrl` (or looking steeply down + moving forward) transitions to `SwimState::Dive` (submerged).
- **Controls**:
  - `WASD`: horizontal swim (`2.8 m/s` surface, `3.4 m/s` sprint-swim, `2.5 m/s` underwater).
  - `Space`: ascend toward surface (or leap/mantle onto low ledges/docks/boats when near the edge).
  - `Ctrl`: dive deeper (clamped above `bed_y + 0.35 m`).
  - **Surface Buoyancy**: in `SwimState::Surface`, body smoothly rides `surface_y` (including waves!) so head stays above water and oxygen recovers (`BREATH_RECOVER_SECONDS = 4.0 s`).
  - **Underwater Vision & Audio**: unify `lighting::water_fog()` + muffled audio filter whenever `camera_eye.y < water_sample.surface_y` on **every** map (not just `Custom`).
  - **Combat**: weapons are holstered/hip-stowed while sprinting underwater; pistol/knife/sidearm usable while treading at surface (or brief surface aim).

---

## 4. Swimming & Diving Animations (`soldier.rs`, `legs.rs`, `clip.rs`)

Add two procedural/clip-blended stances to `Stance`:
1. **`Stance::SwimSurface`**:
   - Torso pitched ~55°–70° forward when moving (vertical ~10° when treading water in place).
   - Alternating freestyle/breaststroke arm sweeps + flutter leg kick scaled by swim speed; head stays level above waterline.
   - Emits subtle surface ripple rings (`water_contact::impact`) and foam bubbles.
2. **`Stance::SwimDive`**:
   - Torso pitched along 3D swim velocity vector (up to ±65°).
   - Smooth frog/breaststroke arm pull + synchronized scissor/flutter kick; periodic rising air-bubble particles from head/mouth.
- Reused identically for the player (3rd-person + over-the-shoulder + FPS swimming hands), allied squad members, civilians, and humanoid enemy soldiers!

---

## 5. Squad Followers & NPC Swimming AI (`allies.rs`, `squad.rs`, `zombie.rs`, `nav.rs`)

### 5.1 Water-Aware Navigation (`nav.rs`)
- Allow `nav` cells with `WaterSample::swimmable` as traversable with a **higher movement cost** (`3.5×` land cost), **restricted to coastal/shallow water (`depth < 12 m` or `< 40 m` from shore)** so flooding `OPEN SEA` / `BIG CITY` harbor never blows up BFS memory or frame time. Use direct 3D steering (no grid flood) for open-ocean squad swimming.
  - Units naturally prefer bridges, piers, and dry shorelines when a short land detour exists.
  - When ordered directly into water, following a swimming player, or crossing an island channel, they seamlessly wade in and swim!

### 5.2 Squad Following & Diving Behavior (`allies.rs`, `squad.rs`)
- Each `Ally` tracks `swim: SwimState`, `swim_y: f32`, and `status: Status` (including `oxygen_spent`).
- When following the player (`FollowMode::Close` / `Bounds`):
  - If the player jumps off the carrier or swims across a lake, followers leap/wade in and swim in loose formation behind the player.
  - If the player dives underwater, followers dive to match the player's target depth (`target_y = player.y`).
- **Autonomous Oxygen Safety (Critical AI Rule)**:
  - Every tick underwater, AI checks `oxygen_ratio = 1.0 - (status.oxygen_spent / BREATH_SECONDS)`.
  - When `oxygen_ratio < 0.30` (roughly 5.4 s of breath remaining), the AI enters `UrgentSurface` override:
    - Immediately swims straight upward (`ascend`) to `surface_y`, ignoring dive-follow depth until `oxygen_ratio >= 0.85` (refilled breath at surface)!
    - Emits a brief radio/bubble cue if in squad, then smoothly resumes diving or following orders.
  - Prevents squadmates or NPCs from ever stupidly drowning while following the player underwater.

### 5.3 Hostiles & Creatures
- Humanoid enemy soldiers can wade and swim across shallow channels/rivers to pursue or flank (also obeying the 30% oxygen auto-surface rule).
- Infected `Shambler`/`Runner` float/thrash slowly across water (or sink/wade in shallow water depending on map rules); aquatic creatures (`Squid`, `Xeno` in water) swim effortlessly without oxygen limits.

---

## 6. Sequenced Rollout

1. **Phase 1 (Universal `World::water_sample` + Player Swim Everywhere)**: Enable player swimming/diving + underwater fog/audio on `OPEN SEA` (`Carrier`), `BigCity`, `Normandy`, `Fortress`, `WaterLab`, and `Custom`, including jumping off the carrier deck and boarding boats from water.
2. **Phase 2 (Swim & Dive Animations)**: Add `Stance::SwimSurface` and `Stance::SwimDive` procedural poses in `soldier.rs` + surface ripple contacts + underwater bubbles.
3. **Phase 3 (Squad & NPC Swimming + Auto-Surface Oxygen AI)**: Add weighted swim cells in `nav.rs`, follower swim/dive tracking in `allies.rs`/`squad.rs`, and the `<30%` oxygen auto-surface safety override, verified by a deterministic headless test (`sandbox/swimming_squad_tour.txt`).
