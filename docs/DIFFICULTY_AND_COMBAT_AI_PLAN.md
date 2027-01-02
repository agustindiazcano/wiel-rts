# Difficulty Levels, Movie-Style Zombie Horde AI, Human CQB & Squad Flank Security Plan

> **Purpose**: Execution plan for global difficulty presets (`Easy` → `Brutal`, default `Medium`), cinematic movie-style zombie horde AI, human-vs-human and human-vs-creature melee shove/shoot loops, soldier ADS firing animations & AI ADS/hip-fire choice, and automatic 360° flank security when the squad follows the player.
> **Status**: Planned (documentation only; no runtime changes yet).
> **Related docs**: [ENEMIES.md](ENEMIES.md), [TACTICS.md](TACTICS.md), [AI_OVERHAUL_PLAN.md](AI_OVERHAUL_PLAN.md), [AI_TRAINING_PLAN.md](AI_TRAINING_PLAN.md), [CONTROLS.md](../CONTROLS.md).

---

## 1. Five Global Difficulty Levels (Default: `Medium`)

Add a persistent `Difficulty` setting (`Easy`, `Medium` [default], `Hard`, `VeryHard`, `Brutal`) in `Esc -> SETTINGS` (and the front menu / custom map launch) plus console command `difficulty easy|medium|hard|very_hard|brutal`.

### 1.1 Scaling Matrix (`Medium` = 1.00× baseline)
Design rule: higher difficulties scale **tactical sharpness, reaction speed, perception, numbers, and lethality** — not absurd bullet-sponge HP.

| Parameter | Easy | Medium *(default)* | Hard | Very Hard | Brutal |
|---|---|---|---|---|---|
| **Player Damage Taken** | `0.65×` | `1.00×` | `1.25×` | `1.55×` | `1.90×` |
| **Squad Damage Taken** | `0.70×` | `1.00×` | `1.15×` | `1.35×` | `1.60×` |
| **Enemy HP** | `0.85×` | `1.00×` | `1.05×` | `1.15×` | `1.25×` |
| **Enemy Sight & Hearing (`senses.rs`)** | `0.75×` | `1.00×` | `1.15×` | `1.30×` | `1.50×` |
| **Enemy Reaction Delay** | `1.35×` (slower) | `1.00×` | `0.82×` | `0.68×` | `0.55×` |
| **Enemy Rifle Accuracy / Burst Control** | `0.75×` | `1.00×` | `1.18×` | `1.35×` | `1.55×` |
| **Wave Size / Spawn Pacing** | `0.75×` | `1.00×` | `1.20×` | `1.40×` | `1.65×` |
| **Zombie Horde Chain-Alert Radius** | `0.75×` | `1.00×` | `1.20×` | `1.40×` | `1.65×` |
| **Infection Rate (`infection.rs`)** | `0.60×` | `1.00×` | `1.20×` | `1.45×` | `1.75×` |
| **Enemy Tactical Flanking / Grenades** | Rare | Standard | Active | Aggressive | Relentless |

- `Difficulty` multiplies on top of the manual enemy sense dials (`senses.rs::Tuning`) without overwriting custom slider values.
- Deterministic tests and CI continue using `Medium` (seed 0) by default, with dedicated unit tests validating all five presets.

---

## 2. Cinematic Zombie AI ("Movie-Style Horde")

Overhaul infected/zombie behavior in `src/game/zombie.rs`, `src/game/wits.rs`, `src/game/zombie/climb.rs`, `src/game/pounce.rs`, and `src/game/zombie/stumble.rs` so zombies feel unmistakably like classic zombie-movie hordes rather than generic bots:

### 2.1 Ambient Roaming & Sensory Wakeup (No Omniscient Lock-On)
- **Wandering / Roaming (`Roam`)**: Unalerted zombies drift and shamble organically through streets, fields, and yards (short random walk legs with pauses, head turns, and loose group drift) instead of standing frozen or magically knowing where the player is.
- **Hearing Gunshots & Explosions**: Shots, blasts, vehicle horns/engines, and sprinting footsteps propagate sound events (`senses.rs`). Zombies within hearing range turn toward the sound source and shamble/run to investigate.
- **Motion-Biased Vision**: Zombies detect **moving targets** (running, sprinting, waving lights) significantly farther and faster than stationary or crouched/prone targets.
- **Horde Chain-Reaction Alert**: When one zombie spots prey or lets out an alert groan/shriek, nearby zombies within chain-alert radius (scaled by `Difficulty`) wake up and join the surge, creating organic rolling waves.

### 2.2 Straight-Line Pursuit, Tight Clumping & Pyramid Piling
- **Direct straight-line pursuit**: Alerted zombies press **straight toward their target** (no tactical cover-taking or wide soldier flanking), pouring through doorways, alleys, and breaches.
- **Dense horde clumping**: Tune `crowd_sep` for zombies so they pack tightly shoulder-to-shoulder, jostling and pushing forward from the rear of the crowd like a real mob.
- **Piling up to climb obstacles (`zombie/climb.rs`)**: When a dense group of zombies packs against a wall, barricade, vehicle, or low roof ledge and enough bodies accumulate at the base, they form a **climbable living heap** — trailing zombies clamber over the backs of the pile to crest the obstacle. A lone zombie or small group cannot pyramid-climb.

### 2.3 Selective Leap / Knockdown (Not Every Zombie Pins)
- **Restrict pounce/pin**: Only a small subset of zombies (fast `Runner` variants, subject to cooldown and per-target concurrency cap) can leap and knock the player/soldier to the ground.
- Standard `Shambler`s and `Brute`s never leap-pin; they overwhelm through numbers, grappling/biting on foot, and cornering.

### 2.4 Melee Shove & High-Speed Sprint-Collision Tripping
- **Player melee shove**: Melee strikes against zombies apply a strong **backward shove impulse**, interrupting bites/grabs and pushing front-row zombies back into the crowd (with brief stagger).
- **Sprint-ramming & tripping (`tumble.rs` / `zombie/stumble.rs`)**:
  - Sprinting fast into a zombie (shoulder-check / high relative velocity) or landing a heavy melee shove can **trip or knock the zombie down** (living ragdoll stumble/fall for `1.0–2.5 s` before scrambling back up), especially on uneven ground, stairs, or when shoved into another zombie or low obstacle.
  - Heavier `Brute` zombies resist tripping (stagger only unless hit by a heavy blast, vehicle, or exosuit).

---

## 3. Human Close-Quarters Combat (Melee Shove & Resume Fire)

Upgrade `src/game/allies.rs`, `src/game/squad.rs`, `src/game/squad/evade.rs`, and enemy riflemen in `src/game/zombie.rs`:

### 3.1 Human-vs-Human Close-Quarters Melee
- When an enemy human soldier and a human opponent (player or allied soldier) close within melee range (`< ~2.2 m`), the enemy soldier executes a **close-quarters melee strike** (rifle butt / bash / knife) rather than clipping through or trying to aim a long rifle point-blank.
- Applies damage + brief stagger/knockback and respects melee cooldowns.

### 3.2 Human AI vs. Zombies / Creatures: Shove-Back + Resume Shooting Loop
- Whenever a zombie or non-human melee creature gets inside danger range (`< ~2.0–2.4 m`) of an allied marine or enemy human soldier:
  1. **Defensive Melee Shove**: The soldier performs a quick **melee bash/shove** that **pushes the creature backward** (`~1.8–3.0 m` knockback + brief stagger/trip chance).
  2. **Immediate Fire Recovery**: Right after creating space, the soldier **immediately transitions back to firing** — dynamically choosing to:
     - **Backpedal while firing** (if space behind is clear),
     - **Hold ground and fire** (if ordered to `H` / `STAY`, in a doorway, or defending a wounded teammate), or
     - **Short sprint to reposition** (if surrounded by multiple creatures).
- Prevents human AI from getting passively chewed to death while stuck in reload/evade loops or firing helplessly into a zombie's chest.

---

## 4. Soldier ADS Firing Animation & AI Free Choice (ADS vs. Hip-Fire)

Upgrade `src/game/soldier.rs`, `src/game/allies.rs`, `src/game/squad.rs`, `src/game/zombie.rs`, and `src/game/player.rs`:

### 4.1 Distinct 3rd-Person ADS Firing Animation
- Ensure every human soldier (player in 3rd-person / over-the-shoulder, allied squadmates, and enemy riflemen) displays a clear, readable **Aiming Down Sights (ADS) firing pose & recoil animation** whenever aiming:
  - Weapon raised cleanly to eye/cheek line, stock seated in the shoulder, elbows tucked, torso angled slightly, head tilted toward optics/irons.
  - Firing while ADS plays crisp **shoulder recoil kick + muzzle climb recovery** without dropping the weapon back to hip height between shots.
- Keep **hip-fire pose** visually distinct (weapon lower at chest/rib level, faster muzzle sweep, looser recoil).

### 4.2 AI Dynamic Choice: ADS vs. Hip-Fire
- Both allied and enemy human AI dynamically select **ADS** or **hip-fire** per shot/burst based on situation (instead of a rigid speed-only lock):
  - **Prefer ADS**: medium/long range (`> 12 m`), peeking from cover/windows, crouching/prone, stationary or slow tactical walk, engaging armored/small targets or taking deliberate aimed shots.
  - **Prefer Hip-Fire**: close-quarters (`< 10 m`), reacting immediately after a melee shove, sprinting/backpedaling away from a zombie horde, or laying quick suppressive bursts on the move.
- Accuracy, spread, headshot chance, and movement speed reflect the chosen stance honestly for both sides.

---

## 5. Squad Follow Formation — Automatic 360° Flank & Rear Security

Upgrade `src/game/squad/follow.rs` and `src/game/squad.rs`:

- **Problem today**: When the marine squad follows the player, marines tend to look in the same forward direction as the player, leaving the flanks and rear uncovered.
- **Sector-Assigned Security**:
  - Partition the squad's idle/moving watch angles around the player's heading (`forward`):
    - **1 marine following**: covers **rear / opposite flank** (`180°` or alternating `±135°` sweep).
    - **2 marines following**: **left flank** (`-90°..-110°`) and **right flank / rear** (`+110°..+150°`).
    - **3+ marines following**: distribute across **front-left** (`-45°`), **front-right** (`+45°`), **left/right flanks** (`±105°`), and **rear guard** (`180°`), rotating smoothly as the player turns.
  - **Dynamic threat override**: If a marine spots an enemy, hears a gunshot/groan, or takes fire in another sector, they immediately snap to engage that threat while unassigned teammates keep covering the remaining sectors (avoiding the entire squad tunnel-visioning one zombie while getting flanked from behind).
  - Applies cleanly in both `CLOSE` and `BOUNDS` follow modes (and while halted in formation).

---

## 6. Phased Implementation Plan & Verification

1. **Phase 1 — Global Difficulty System (`Easy`..`Brutal`, default `Medium`)**:
   - Add `Difficulty` enum, scaling table, menu/settings row, persistence, and console command; wire multipliers into `senses.rs`, `zombie.rs`, `allies.rs`, `player.rs`, `infection.rs`, and wave spawners.
2. **Phase 2 — Movie-Style Zombie Horde AI & Shove/Trip Physics**:
   - Add ambient `Roam` state, gunshot/motion wakeup, horde chain-alert, straight-line dense horde pursuit, multi-zombie heap-climbing gate (`zombie/climb.rs`), selective Runner-only pounce cap, player melee shove knockback, and high-speed sprint-ramming trip/stumble (`tumble.rs` / `zombie/stumble.rs`).
3. **Phase 3 — Human CQB Melee & Shove-Then-Shoot Loop**:
   - Wire enemy human-vs-human close melee and universal human-AI-vs-creature melee shove-back + immediate resume-firing recovery (backpedal/hold/reposition).
4. **Phase 4 — Soldier ADS Firing Animation & AI ADS/Hip-Fire Choice**:
   - Refine 3rd-person ADS pose + shoulder recoil animation in `soldier.rs` and let allied/enemy AI choose ADS vs. hip-fire contextually.
5. **Phase 5 — Squad Follow 360° Flank & Rear Security**:
   - Implement sector-assigned watch angles in `squad/follow.rs` with threat-override hysteresis so following marines always cover flanks and rear.
6. **Verification**:
   - Deterministic unit tests (all 5 difficulty levels, zombie roam-to-gunshot alert, selective pounce, melee shove knockback + trip, human shove-then-shoot loop, squad 360° sector assignment) + headless visual tour capturing ADS firing poses and flank-covering formation.
