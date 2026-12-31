# Enemies: regulated senses, the stalker and the infection

Continues [TACTICS.md](TACTICS.md), which has the table of senses and the rules of stealth. Everything here is in `Esc` → `SETTINGS` → `ENEMIES` and in the console.

## What was wrong with the vision
Review of the perception that came with stealth, and what changed:

| Found | Now |
|---|---|
| The angle of view had a hard edge: at 48° an infected saw at full range, at 49° nothing | Corner of the eye: 35° more on each side, at 45% of the range |
| Hills did not hide anybody, only walls did | `World::seen` stops at the ground too |
| A noise crossed walls without loss | Behind a wall it reaches half as far (`MUFFLED`) |
| Burning somebody, or hitting them up close, did not warn them | Any wound tells them where it came from |
| The ranges were constants in the code | Five dials, from 25% to 200% |
| In the command view the player shot on their own and gave the squad away | They hold their fire, like the squad |

Outside stealth the hostiles still know where everybody is, so the dials do nothing there, except to the stalker. That keeps the difficulty of the waves.

## Dials (`senses.rs`, `Tuning`)
Sight range, angle of view, hearing (down to 0%, deaf), memory and reaction speed. They multiply the table of each unit, so a sniper goes on seeing farther than an infected. The squad keeps its own eyes. The cones on the ground show the regulated values. They last until the game closes.

## Stealth
- The eye over the `STEALTH` bar opens with the highest suspicion within 70 m.
- **Sneak attack**: a hit on somebody below the suspicion threshold does double damage with a bullet and triple up close.

## Levels of intelligence (`wits.rs`)
The senses say how far each hostile perceives; its level says what it does with that. Only the stalker hunts like the alien of *Alien: Isolation*.

| Level | Who | Closing in | When it loses somebody | Warns its level at |
|---|---|---|---|---|
| Drone | Infected, scarabs, worms, amalgams, sowers | Straight | Goes to the last place and stays there | 8 m |
| Beast | Xenomorphs, raptors, rex, squid, mantis, tyrant, queen, harpies, lurkers | From the sides, 34° off the straight way, over open ground | Follows their way for 0.6 s and looks around up to 5 m | 14 m |
| Tactical | Riflemen, androids, juggernauts, sentinels, walkers | Riflemen, from cover to cover | Works out 1.5 s of their way and splits the search up to 12 m | 20 m |
| Hunter | The stalker | Straight, and paced by the director | Works out 1.5 s and searches up to 9 m | Nobody |

Closing in from the sides also happens outside stealth. Searching only matters in stealth, and to the stalker. `tactics` counts the hostiles of each level.

## Infected behavior plan

1. **Detect.** Keep existing sight and hearing gates. Only score targets that pass detection. Prefer reachable, standing prey. Footsteps can draw several infected toward the same target.
2. **Pursue.** Shamblers and Warriors press toward nearby prey. Brutes and Amalgams favor larger targets. Runners react most strongly to footsteps. Infected do not use an opponent's reload state or facing to choose a victim.
3. **Navigate.** Ordinary infected walk around obstacles or pile up at a wall. Only the infected Runner can vault or hide briefly under heavy fire.
4. **Attack.** Only the Runner attempts a jumping pin, with a 35% chance per eligible attempt and a cooldown. Other infected attack on foot. Aliens and animal predators keep their separate leap rules. Armed soldiers retain tactical targeting and cover.
5. **Verify.** Check the infected target scores, pounce rules, heap navigation and squad rescue tests after changing these behaviors.

## Combat AI behaviors (`dodge.rs`, `pounce.rs`, `zombie.rs`)
- Infected shamblers and runners steer around a body blocking the front of the crowd when the side path is clear. A lone shambler keeps a direct route.
- Social predators wait up to 2.5 seconds for nearby packmates. Heavy beasts press the center and alien runners take the widest flanks, turning inward as they approach.
- Riflemen track their target and raise the weapon before firing at range. Heavy suppression keeps them behind cover until it eases.
- **Zig-zag approach and lateral dodges**: agile creatures (xenomorphs, runners, raptors, mantises and scarabs) weave in a dynamic serpentine zig-zag over open ground (4.5 to 28 m), burst-sprint under 12 m, and juke laterally when taking fire. Advancing enemy riflemen angle diagonally and sidestep or backpedal if rushed within 5.5 m.
- **Alien climbing** (`leap.rs`): xenomorphs scale walls and vehicles up to 3.0 m (`XENO_CLIMB`), mantises up to 2.4 m, and xenomorphs and raptors reach up to 2.5 m onto elevated targets.
- **Pounce and pin** (`pounce.rs`): xenomorph runners and warriors, raptors, mantises and the stalker coil for 0.28 s, leap on a ballistic arc from 4.5 to 10.8 m, knock the victim flat on their back, and maul every 0.55 s until killed, shoved, or shot mid-air (which cancels the leap and staggers them). Squadmates prioritize pinning predators first.
- **Hide and ambush**: wounded agile beasts (below 78% HP) briefly break line of sight behind nearby cover before flanking back out.
- **Heavy meat-shielding**: fragile, agile and ranged hostiles (runners, sowers, scarabs and riflemen) advance behind nearby Brutes, Juggernauts and Walkers within 7.5 m along the threat axis.
- **Flanked riflemen**: enemy riflemen seek cover immediately on contact and relocate right away when `cover::shelter` drops below 25%.
- **Shader combat poses** (`anim_xeno.wgsl`, `anim_beast.wgsl`, `anim_zombie.wgsl`): while alive, negative `anim_params.z` encodes mid-air pounce lunge, pinning maul frenzy, coil/climb/ambush crouch, and lateral dodge bank without adding instance fields.

## The stalker (`stalker.rs`), off by default
One creature with 1500 HP that hunts by its senses alone, in stealth or not. Two parts:

- **Director**. Knows where the player is and measures the *menace*: it rises with the creature closer than 24 m and while it chases, and falls otherwise. At the top the creature leaves, unless it sees somebody. Below 25%, and after a pause, it comes back.
- **Creature**. Sees 26 m, 130°, hears more than anybody and searches for 18 s. While it notices nothing it goes to a place the director picks.

The director never gives the place of the player: only a point between 40% and 100% of a radius that closes from 30 to 13 m while nobody is found. A test checks it.

Fire drives it off for 26 s, and each time for 38% less, down to 5 s. Losing 35% of its health in a visit also makes it leave, and it heals while it is away. It can be killed, and does not come back until the battle restarts. The waves do not count it. It does not appear on OMAHA BEACH, in the labs, in space or during cinematics.

## The infection (`infection.rs`), on by default
A bite of an infected leaves a load `v`, the share of the body it has taken: 0.005 per point of damage. From there it grows with what is infected and with what is left to infect:

    dv/dt = 0.045 v (1 - v)        below v = 0.01 the body wins and it recedes

There are no separate rules for several bites or for deep ones: they start farther along the same curve.

| Case | Load | Fever (0.40) | Turns (0.95) |
|---|---|---|---|
| One bite of a Runner (8.5) | 0.043 | 60 s | 135 s |
| One bite of a Shambler (11) | 0.055 | 54 s | 129 s |
| One bite of a Brute (22) | 0.110 | 37 s | 112 s |
| Three bites of a Shambler | 0.165 | 27 s | 101 s |

- **Fever** takes up to 35% of the speed.
- **Treatment**: a medkit leaves 4% of the load, a bandage 60%. Below a load of 0.25 a medkit cures; later it only buys time. Medics and the infirmary lower it by 40% per second.
- **Turning**: soldiers get up as Runners 6 s after falling, and leave their backpack. Civilians of LV-2, workers and pedestrians killed by an infected get up as Shamblers. They count for the wave. The player dies.
- Xenomorphs, beasts, machines and soldiers do not infect.

**On CHIMERA OUTBREAK** the spores feed the same load, so the same things cure it and the same bar shows it. What changes there:

- The body clears it on its own below 0.55. From there on it needs a medic (within 30 m), a medkit or the infirmary, and it hurts the player.
- The amalgams infect too. Whoever turns becomes an amalgam at once, and the organism raises every body, bitten or not.
- `infection off` stops the bites, and the load always recedes in clean air. The spores go on, since they are the map itself.

## Where it comes from
The pages themselves could not be opened from the machine where this was written: only what a search engine quotes from them. Check them before relying on a detail.

- *Alien: Isolation*: a director that follows the player and the alien, a menace gauge that sends the alien away at its peak, and an alien with its own senses and several kinds of vision. Tommy Thompson, [The Perfect Organism](https://www.gamedeveloper.com/design/the-perfect-organism-the-ai-of-alien-isolation) and [Revisiting the AI of Alien: Isolation](https://www.gamedeveloper.com/design/revisiting-the-ai-of-alien-isolation).
- *Skyrim*: detection adds sound, sight and skill, each reduced by distance, and sound is worth 0.3 without a line of sight. [Detection](https://ck.uesp.net/wiki/Detection) and [Sneak](https://en.uesp.net/wiki/Skyrim:Sneak), UESP.

Taken from them: the split between director and creature, the menace, vision by zones, muffled sound and the eye. Our own: every number, the fear of fire that wears out as a formula, and the infection. Left out: vents, a behavior tree (a fixed order of priorities is enough for one creature) and a sneak skill, because the game has no character skills.

## Limits
- Light is one value per map: standing under a lamp does not show more.
- A soldier that turns looks like any infected, without its uniform.
- Soldiers on board of a vehicle turn when they get off.
- The numbers were chosen by calculation and tests, not by playing.

## Try it
```sh
wiel_rts --headless --maps sandbox/out/empty --script sandbox/sneak_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/stalker_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/infection_tour.txt
wiel_rts --headless --maps sandbox/out/empty --script sandbox/combat_ai_tour.txt
wiel_rts --headless --novsync --maps sandbox/out/empty --script sandbox/bench_combat_ai.txt
```
Console: `senses info|reset`, `senses sight|angle|hearing|memory|reaction PERCENT`, `stalker on|off|info`, `infection on|off|info` and `infect PERCENT [ALLY]`.

## Cost
Simulation per frame (`cpu_update_ms`), median of three alternating runs of 4 s, `iter` profile, on a cloud machine with a software GPU, with the stalker and the infection off:

| | Before | After |
|---|---|---|
| 18 soldiers against 60 riflemen | 0.240 ms | 0.226 ms |
| Stealth, 80 hostiles | 0.162 ms | 0.171 ms |

The second one is about 5% more; with runs that differ by up to 14%, it is within the noise. The frame rate was not measured, since there was no real GPU.
