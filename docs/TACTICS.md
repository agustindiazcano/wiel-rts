# Tactics: cover, senses, stealth and the squad

How soldiers of both sides use cover, what each unit sees and hears, and how the squad decides. The keys are in [CONTROLS.md](../CONTROLS.md).

## Files
| File | What it does |
|---|---|
| `src/game/cover.rs` | Finds places behind objects and measures how much of a body they hide |
| `src/game/senses.rs` | Range, angle and hearing of each unit; noise of each weapon; how much somebody shows |
| `src/game/gait.rs` | Walk, run and sprint of everybody on foot, and the breath |
| `src/game/dodge.rs` | Lateral combat sidesteps and torso bank for soldiers and agile creatures |
| `src/game/pounce.rs` | Predator pounce-and-pin leap, maul cycle and rescue rules |
| `src/game/squad.rs` | What each allied soldier does, the targets, the turns to move and the radio |
| `src/game/squad/follow.rs` | How the squad goes with the player: close, by bounds or staying |
| `src/game/world/changes.rs` | The last places where the shape of the map changed |
| `src/game/squad/arsenal.rs` | Autonomous weapon switching, emergency sidearm draw, scavenging and ammo sharing |
| `src/game/placing.rs` | Placing soldiers with the right button: the drag, the preview and its silhouettes |
| `src/game/tactics.rs` | Joins all that with the game: keys, orders to cover, cones and HUD |
| `src/game/zombie.rs` | Perception, cover, flanking, meat-shielding and ambush behavior of hostiles |

## Cover
- Nothing is marked by hand. `cover::find` walks the colliders of the map (sandbags, crates, walls, building corners, rubble heaps, fallen tree trunks and whatever was built), stationary vehicles (`World::hulls`, using their exact rotated box), and active craters (`World::craters`), looking at the side away from the enemy. Inside `TOWN`, `SNOW TOWN`, `HOSPITAL SIEGE` and made-map buildings, `cover::find_window` finds unbroken windows on the soldier's current floor facing the threat.
- There are three heights (`Spot::height`). **Low** (0.55 to 0.80 m): it only hides somebody lying down. **Medium** (up to 1.35 m): the soldier hides kneeling and rises to shoot. **High**: it hides next to an end and steps out to shoot, probing step-out offsets (`0.36..0.96 m`) so oblique fire clears the corner.
- A place needs a way in (`has_way_in`): a straight meter and a half with room for a body, to some side. The holes between the bags, the crate and the drum of a corner are not offered, since nobody gets into them.
- A place also knows which way it protects (`Spot::face`: where whoever hides there looks with nobody to shoot at) and what it depends on (`Spot::holder`: a solid box, a stationary vehicle, a building window or a crater). `Spot::stands` says whether that is still there; if a vehicle drives away, a window is blown out or a crater is restored, soldiers leave the spot at once.
- `cover::shelter` gives the share of the body, from 0 to 1, that is hidden from a shooter by static boxes, stationary vehicles (exact rotated hull), interior walls and window sills on any floor, or a crater rim. Enemy rifles hit less in that proportion. It applies to the player too, and the HUD shows it as `COVER 60%`.
- Low walls also stop the bullets that come under their top (`World::trace_low`). Whoever leans on one shoots over it. This is the same for both sides: an enemy rifleman with a low wall halfway looks for a clear line.
- In a test with six riflemen, kneeling behind sandbags took 36% of the hits of standing in the same place (average of 600 runs).

## Postures
Only when still. On the move they give the old values (30% less spread crouched, 50% prone) and no extra damage.

| Weapon | Spread crouched | Spread prone | Damage crouched | Damage prone |
|---|---|---|---|---|
| Scoped rifles | -55% | -85% | +12% | +25% |
| Machine guns and launchers | -45% | -72% | +8% | +18% |
| Rifles and submachine guns | -35% | -58% | +4% | +8% |
| Pistols, shotguns, flamethrower | -30% | -50% | none | none |

The numbers are in `WeaponKind::brace`. They are the same for the player and for the squad.

## What each unit perceives
Range in daylight of somebody standing still in the open is 85% of the first column.

| Unit | Sight | Angle | Hearing | Memory |
|---|---|---|---|---|
| Soldier with a scoped rifle | 75 m | 70° | 100% | 14 s |
| Soldier with a machine gun | 42 m | 110° | 100% | 14 s |
| Soldier with a rifle | 36 m | 120° | 100% | 14 s |
| Soldier with a submachine gun or a launcher | 30 m | 125° | 100% | 14 s |
| Soldier with a pistol or a shotgun | 26 m | 130° | 100% | 14 s |
| Shambler / Runner / Brute | 15 / 18 / 12 m | 95° / 100° / 85° | 50 / 60 / 40% | 5 to 6 s |
| Xenomorphs | 23 m | 140° | 85% | 8 s |

The other creatures are in `senses::hostile`. The player can regulate all of this, and a corner of the eye, sneak attacks, a stalker and an infection came later: see [ENEMIES.md](ENEMIES.md).

- **Showing less**: crouched -30%, prone -60%, dark map up to -45%. Moving fast shows more. The flashlight at night and the flash of a shot give you away.
- **Noise**: steps reach 3 m at a walk, 8 m at a run and 13 m at a sprint, and less crouched. Shots go from 34 m (pistol) to 76 m (sniper rifle), and an explosion reaches 95 m. Hearing is the share of that distance at which a unit hears it.
- The squad always uses these ranges to choose targets. In a fight, or when a bullet passes close, everybody looks in all directions.

## Stealth (`U`)
1. The player and the squad crouch and hold their fire. The cones of view of the hostiles around are drawn on the ground: pale while they suspect nothing, orange when they suspect, red when they have seen somebody.
2. Suspicion grows with time in view, faster the closer you are. Halfway, the hostile walks to where it saw or heard something. At the top it attacks and warns its companions nearby.
3. When somebody is found, the squad and the drones open fire. If the hostiles lose you, they search the last place and give up when their memory ends.

Leaving stealth reveals you: outside it every hostile knows where you are, as before, so the waves did not change.

## The squad
Each soldier takes the most urgent goal of this list:

1. **Evade**: something that only bites comes closer than 5 to 9 m, depending on the weapon. The soldier steps back and goes on shooting; under 3 m it turns around and sprints, and then fires again. It stays within 16 m of the player, or 7 m of the place of its order. **Melee**: told to hold (`H`), or cornered, it fights on the spot.
2. **Guard**: an enemy chases the player. The two closest soldiers stand between them; the rest shoot the chaser first.
3. **Dash / Cover**: runs to cover, then alternates between shooting and hiding. The more fire it takes, the longer it hides. If it is flanked, it looks for another place.
4. **Advance**: only whoever may move up (`Shift` + `H`). With nobody else on the move, one goes up to a closer cover while the rest fire.
5. **Escort**: next to the player, or where it was sent. It crouches to shoot, and lies down with a heavy or scoped weapon or under heavy fire.

Creatures and riflemen are fought differently: distance is what protects from claws, and cover from bullets. Nobody backs away from a rifleman, and nobody waits behind a wall for something that bites. The soldier of the player does the same in the command view when it has no order.

On escort duty the squad limits how many people run for cover at once. Targets are shared out, with top priority on predators pinning a teammate or the player. Soldiers now take cover on contact against melee hostiles as well (within a 10 m leash) and abandon cover immediately to evade if melee creatures rush inside comfort range. When the player leaves, they leave.

They say what they do on the radio (bottom left): contact, moving, covering, reloading, man down, pinned, low ammo, mag handoff and resupplied.

### Following the player (`F4`)
What soldiers without an order do when the player walks away. The choice lasts from one map to the next. Until the player makes one, THE VAULT and HOLLOW STATION start in `CLOSE`: they count who is inside a lift or behind a gate when it closes.

| Mode | What they do |
|---|---|
| `CLOSE` | They go along step by step, in a ring around the player |
| `BOUNDS` (by default) | Each one has a post: the last cover it took, or where it stood. It stays there until the player is over 20 m from it (`Shift` + `F4`: 15, 20 or 25 m), and then runs to cover near the player, or to a place next to them when there is none |
| `STAY` | They keep their post, and take cover only within 4 m of it. `F3` calls them once, and they stay again where they arrive |

- By bounds, a place out of the reach of the player is never chosen: they would have to come back from it at once.
- In the last two nobody goes up to a closer cover without an order. The rest of the goals above still apply: evading, and by bounds also guarding.
- A floor up or down counts double. On the roofs and inside the buildings of BIG CITY, and towards another floor or a room of TOWN, there is no search for cover.
- Direct control (`Enter`) no longer takes out of its cover whoever comes along, except in `CLOSE`.

### Keeping still
Whoever is in cover leaves it only for one of these reasons:

| Reason | Detail |
|---|---|
| Order | Any but `H`: told to hold, a soldier keeps the cover it has, or the one it runs to |
| Grenade | It goes back to the same cover afterwards |
| Something that bites | Told to hold, it goes back too |
| Flanked | For 2.5 s, or 0.5 s under fire, and only when there is a better place to go |
| Broken cover | At once |
| The player leaves | See the table above |
| The end of the fight | 20 s with nobody in sight (`LULL`); 4 s in `CLOSE` when the player walks away |

### When the map changes
A wall that falls, a crater, broken ice, a drum that blows up, a crate that is lifted or lands, and a lamppost, tree or sign that topples are noted in `World::changes`, which keeps the last 16 without asking for memory. Whoever has its cover within 1.5 m of one decides again at once, also in a place that the player chose. Fallen trees settle into low trunk cover (`0.78 m`) and call `changes.note` and `nav.touch` again once at rest. A new thing that changes the map calls `changes.note` next to `nav.touch`.

### Movement under fire

For a shared ground order against riflemen, alternate ranks provide covering fire in 2.8 s turns. A soldier needs a target, ammunition and permission to fire. The covering soldier stops, crouches when possible and reduces the pause between bursts. The moving soldier looks for shelter up to 4 m around a point 6 m ahead, with at least 1.5 m of progress toward the goal. An exposed soldier under heavy fire searches within 8 m in any direction. Temporary cover preserves the destination and queued waypoints. A direct run skips these turns. Manual postures and indoor routing limit automatic cover searches.

AI soldiers turn at up to 4.6 radians per second from the hip and 2.7 with sights raised. An aimed shot requires at least 80% sight alignment and near-walking speed. A full raise takes about 0.20 s for a pistol, 0.26 s for a compact weapon, 0.35 s for a rifle and 0.53 s for a heavy or scoped weapon. The player keeps direct mouse control.

### Placing soldiers
In the command view the right button marks the place and, dragged, where they look (`placing.rs`). What the silhouettes show is what the order does: both use `squad::order_spot` for cover and `squad::formation_place` for the rest.

- With a side to look at, cover is chosen against an enemy 40 m away on that side. Without one, against the closest known enemy, or beyond the place.
- The percentage is `cover::shelter` in the posture of the silhouette.
- The place that the player chose is `Brain::place`. Whatever takes the soldier away (an advance by bounds, something that bites, a grenade), it goes back while the order lasts. Another order, a flank under fire or broken cover end it.
- The soldier of the player gets a place of its own, that nobody else has. Before, it went to the point of the click, on top of whoever had cover there.
- On TOWN, SNOW TOWN and HOSPITAL SIEGE orders to the street use cover too, never inside a house.
- The preview makes two searches for cover in each frame, at most: with eight soldiers it is complete in four.

A posture given by the player (`X`, `Z`) is kept in combat, and on the way to cover.

Enemy riflemen that are not at a fixed post seek cover immediately on contact, kneel between bursts and to reload, check `cover::shelter` to relocate right away when flanked, and abandon cover to evade or sidestep if rushed inside 5.5 m.

## Lateral dodges, weapon switching and logistics
- **Lateral dodges** (`dodge.rs`): soldiers sidestep perpendicular to incoming fire or close rushes (angled slightly back), spending breath (`12.0`) and banking their torso (`Dodge::bank`). Enemy riflemen and agile creatures use the same system.
- **Autonomous weapon switching** (`squad/arsenal.rs`): when a primary runs dry with a threat under 13.5 m, or runs out of spare magazines, a soldier draws a loaded sidearm or backup weapon (`0.36 s` swap) instead of stalling on a long reload. Snipers and heavy gunners switch to a close-quarters weapon below 12 m and back to their primary above 16.5 m.
- **Ammo sharing and scavenging** (`squad/arsenal.rs`): a soldier with 0 spare magazines for their primary receives one from a nearby teammate (`<= 12 m` scan, `<= 3.2 m` handoff) who holds at least 2. Out of immediate danger (`pressure <= 0.35`), allies scavenge nearby ground stashes (`<= 12 m`) for needed magazines, grenades, medkits/bandages or loaded weapons.
- **Procedural combat poses** (`soldier.rs`): `Offhand::Swap` dips the weapon during swaps, `Offhand::Reach` reaches out for scavenging and mag handoffs, `Hauling::Pinned` puts a pinned soldier flat on their back pushing defensively upward, and dodges bank the upper body.

### Where it comes from
The split between a coordinator and individual goals follows the AI of F.E.A.R.: Jeff Orkin, [*Three States and a Plan: The A.I. of F.E.A.R.*](https://gdcvault.com/play/1013394/Three-States-and-a-Plan), GDC 2006. Its squads only had simple orders (get to cover, advance from cover to cover, advance in line, search), and flanks came out of them. The spoken lines are there so that the player notices the coordination.

There is **no planner** (GOAP) here: with a list of goals this short, a fixed order gives the same result and costs less.

## Leaning, jumping and grenades
- **Leaning** (`lean.rs`): behind something too tall to shoot over, the squad and the riflemen step to its end and lean out only to fire; reloading and between bursts they are back behind it. What shows is 45% of the body. The player does the same by hand, stuck to a wall with `Left Ctrl`.
- **Jumping** (`leap.rs`): when the straight way is closed by something thin and wide, soldiers of both sides jump it (up to 1.35 m) or climb over it (up to 2.4 m) instead of going around. The infected that run and the raptors only clear the low ones. It takes breath.
- **Grenades** (`squad/grenades.rs`): a soldier throws one at four hostiles together or at a rifleman behind cover, between 9 and 18 m, with a clear arc and nobody of the squad within 8 m; one every 6 s at most. Riflemen do the same to whoever is behind cover. Whoever has a grenade of the enemy at their feet runs from it and warns the rest.

## Entering a room (`O`, `entry.rs`)
- Up to six soldiers line up at both sides of a door, against the wall. Where something is in the way they form a second row.
- `O` again: one throws a stun grenade and they go in by turns. The first two take the sides, the next two go deeper along the walls, the fifth covers the front and the last one stays at the door looking back.
- With no enemy left in the room it is marked as clear. It works on the maps whose buildings are entered floor by floor: TOWN and HOSPITAL SIEGE.
- The gunmen of HOSPITAL SIEGE (`Post::Guard`) stay in their rooms and only know of whoever they see.

## How well the squad uses cover today
`drill SCENE [still|moves|holds]` sets a fixed fight and measures it: five soldiers against eight riflemen 30 m away, replaced as they fall. `still`: the player does not move. `moves`: they run 9 m to a side and back, with stops. `holds`: everybody is told to hold after six seconds. The scenes are a street, a car park and the ground floor of the flats of TOWN, and a field of RED MESA.

Before any change to the squad, with the enemies of pull request 116, 12 fights of 30 s of each kind, with fixed seeds:

| Scene | Player | Protected | In a place of cover | Walked to follow, m per minute | Places left per fight | Hurt |
|---|---|---|---|---|---|---|
| Street | still | 14% | 14% | 9 | 1 | 23 |
| Street | moves | 0% | 0% | 171 | 5 | 35 |
| Street | holds | 12% | 1% | 9 | 1 | 23 |
| Cars | still | 89% | 80% | 7 | 19 | 100 |
| Cars | moves | 65% | 41% | 52 | 17 | 133 |
| Cars | holds | 95% | 14% | 2 | 5 | 43 |
| House | still | 96% | 0% | 2 | 0 | 3 |
| House | moves | 78% | 4% | 126 | 8 | 115 |
| House | holds | 96% | 0% | 2 | 0 | 3 |
| Field | still | 81% | 18% | 3 | 0 | 29 |
| Field | moves | 57% | 6% | 101 | 13 | 41 |
| Field | holds | 83% | 2% | 3 | 1 | 28 |

*Protected*: at least half of the body is hidden from the closest rifleman. *Hurt*: health lost by the whole squad in a fight.

- When the player moves, following wins over cover: 20 times more meters or so in the street, and most of the places are left because the player got away from them.
- Among cars, 12 of the 19 places are left because the squad takes the fight for over: `calm` only counts whom somebody sees, and riflemen behind a car are not seen for 4 s.
- Told to hold (`H`), everybody forgets the place of cover (5 of 5). They stay where they are, so here they were not hurt more, but they stop rising and hiding, and among cars they shoot down 4.5 instead of 7.8.
- Going up to a closer cover without an order happens once per fight: it is not what makes them wander.
- Hardly anybody falls in 30 s (0.4 per fight at most): compare health lost and not the fallen.

### By bounds, against step by step
The same 12 fights with the two ways of following (`F4`), in one build:

| Scene | Player | Protected | Walked to follow, m per minute | Hurt | Shot down |
|---|---|---|---|---|---|
| Street | still | 14% → 30% | 9 → 0 | 27 → 15 | 22 → 22 |
| Street | moves | 0% → 17% | 169 → 42 | 40 → 13 | 21 → 22 |
| Cars | still | 89% → 95% | 7 → 0 | 104 → 59 | 9.0 → 4.1 |
| Cars | moves | 65% → 95% | 52 → 0 | 173 → 57 | 8.2 → 3.6 |
| House | still | 95% → 94% | 2 → 0 | 0 → 15 | 16 → 19 |
| House | moves | 76% → 93% | 124 → 0 | 128 → 16 | 12 → 20 |
| Field | still | 77% → 92% | 3 → 0 | 30 → 27 | 20 → 19 |
| Field | moves | 58% → 76% | 102 → 20 | 33 → 38 | 20 → 21 |

- In the car park they shoot down half as many: both sides stay behind the cars, out of sight.

### Keeping still, against before
By bounds, with the player still, the same 12 fights:

| Scene | Places left per fight | In a place of cover | Hurt | Shot down |
|---|---|---|---|---|
| Street | 1.0 → 0 | 32% → 32% | 15 → 19 | 22 → 22 |
| Cars | 10.6 → 0.7 | 47% → 90% | 59 → 64 | 4.1 → 2.8 |
| Cars, told to hold | 5.0 → 0 | 13% → 91% | 45 → 48 | 6.2 → 3.6 |
| Field | 9.8 → 0.8 | 56% → 70% | 27 → 36 | 19 → 18 |

- Among cars the fight gets stuck: both sides hide, and the squad sees somebody 7% of the time. Neither moving up on their own nor choosing only places with a line of fire changed that (3.2 and 2.2 shot down, against 2.8). Step by step with the player on the move they shoot down 8.6, but they lose twice the health. It is for suppression and flanking.

### Self-preservation scoped to uncovered soldiers
Rule 1b (`squad.rs`) now applies only to soldiers with no cover spot and not running to one (`b.spot.is_none() && !b.goal.moves()`), so it no longer interrupts a dash to cover. Measured against `main` (`d2765fe`), 12 fights per scene, `DRILL_FOLLOW=bounds`:

| Scene | Places left per fight | In a place of cover | Hurt | Shot down |
|---|---|---|---|---|
| Street (still / moves / holds) | 1.0 → 0.1 / 3.7 → 2.2 / 1.0 → 0.0 | 52% → 54% / 40% → 40% / 51% → 53% | 19 → 26 / 17 → 17 / 15 → 11 | 8.8 → 6.3 / 14.3 → 15.9 / 13.1 → 10.3 |
| Cars (still / moves / holds) | 4.6 → 2.8 / 7.4 → 3.9 / 0.7 → 0.7 | 88% → 88% / 84% → 85% / 93% → 93% | 128 → 123 / 93 → 84 / 128 → 128 | 5.7 → 5.7 / 6.0 → 5.8 / 5.0 → 5.0 |
| Field (still / moves / holds) | 2.8 → 1.2 / 6.4 → 3.7 / 1.2 → 0.0 | 60% → 61% / 41% → 41% / 59% → 62% | 0 → 0 / 5 → 1 / 0 → 0 | 10.7 → 11.3 / 12.4 → 12.5 / 13.0 → 12.9 |

Run it again with `cargo test --profile iter drill::tests::numbers -- --ignored --nocapture` (`DRILL_SEEDS`, 6 by default; 12 take two minutes; `DRILL_FOLLOW=close|bounds|stay`; `DRILL_FREE=1` lets them move up).

## Limits
- Inside the buildings of TOWN soldiers do not look for cover: orders to floors and windows (`garrison`) still apply.
- Soldiers at a fixed post (OMAHA BEACH) do not change places.
- Bodies left behind do not raise the alarm.
- Nobody climbs or throws grenades inside the buildings, nor jumps from one floor to another.
- `U` and `M` do nothing in the labs.

## Try it
```sh
wiel_rts --headless --maps sandbox/out/empty --script sandbox/cover_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/more_cover_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/follow_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/placing_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/self_preservation_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/falling_props_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/stealth_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/lean_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/combat_ai_tour.txt
wiel_rts --headless --novsync --maps sandbox/out/empty --script sandbox/bench_tactics.txt
wiel_rts --headless --novsync --maps sandbox/out/empty --script sandbox/bench_combat_ai.txt
```
Console: `place X Z FX FZ` (go there and look towards the second point; alone, what the preview shows), `follow close|bounds|stay [METERS]`, `hold` and `free` for the selected ones, `stealth on|off`, `cones on|off`, `soldiers N DIST`, `topple [RADIUS|info]` and `tactics`, which prints what every soldier is doing.

## Cost
Eighteen soldiers against infected on EARTH OUTPOST at night, TOASTER, Intel UHD 620, `iter` profile, `--headless --novsync`, six alternating runs of 4 s per version:

| | Before | After |
|---|---|---|
| Simulation per frame, median | 0.375 ms | 0.379 ms |
| Simulation per frame, range | 0.33 to 0.73 ms | 0.30 to 0.92 ms |

Other programs were compiling at the same time, so a small difference would not show. Against 60 riflemen the simulation took 0.30 ms per frame, and 0.44 ms in stealth with 80 hostiles (one run each). Nothing allocates per frame; the squad makes at most two searches for cover in one frame.
