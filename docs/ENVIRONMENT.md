# Environment: surfaces, conditions, torn bodies and what the squad plants

Code: `hazards.rs` (surfaces, drums and thrown cans), `harm.rs` (conditions of a body), `gore.rs` (pieces), `zombie/flesh.rs` (wounds of the hostiles), `zombie/climb.rs` (climbing and heaps) and `gadgets.rs` (charges, claymores, sentry guns). The map to try it is PROVING GROUND (`map proving`).

## Surfaces
A surface is a round stain on the ground. The same rules serve the player, the squad and the hostiles.

| Surface | What it does | What changes it |
|---|---|---|
| Fuel | Soaks whoever steps on it | Any flame turns it into fire |
| Fire | Sets bodies on fire | Water puts it out |
| Water | Wets: puts out fire and washes fuel and poison off | |
| Poison | Poisons for as long as somebody stands in it, and a while after | |
| Toxin (gas) | Hurts and slows down whoever breathes it | A flame makes it explode |
| Radiation | Adds a dose that goes down very slowly | Medicine |
| Biomass | Infects the player and the squad, 2% per second (see [ENEMIES.md](ENEMIES.md)); it does nothing to the hostiles | |

The squad walks around the surfaces that harm, unless the order is to go into one.

## Drums
What a drum holds goes by its color, on every map: red is fuel, green poison, yellow radioactive waste and blue water. The rest are empty. Shots, flames and explosions break them. A drum of fuel burns for 2.6 s before it blows up (6.2 m, 230 of damage).

A drum in somebody's hands, or thrown, does not count as a drum with something inside until the map starts again.

## Conditions
| Condition | Damage per second at its worst | Who suffers it |
|---|---|---|
| On fire | 9, and up to 2.8 times more with fuel on | Everybody; machines a third, the infected a quarter more |
| Poisoned | 5 | People and beasts |
| Toxins | 8, and up to 30% slower | People and beasts |
| Irradiated | 6, from 35% of the dose on | People and beasts |
| Wet | 4 | Machines only |

The dead and the aliens stand poison, toxins and radiation. Whoever is wet does not catch fire, unless they are also soaked in fuel. Medics, medkits and bandages cure what is in the blood.

## Legs
Wounds in the legs never kill. Past 42% of the health in damage to them, the legs give way and the unit crawls: people, infected, aliens and beasts. First aid gets them up. Without it, the squad mends slowly by resting (`dt / 70` per second); the legs of the player start to mend 4 s after the last hit and hold again in 15 s at most. Meanwhile the player can kneel or lie (`X`, `Z`, `Space`), but not stand.

## Torn bodies
An explosion that kills somebody close to it tears them apart, and hostiles can also lose limbs and go on. Nothing can be carried, raised or infected afterwards. A soldier's belongings stay on the ground.

## Climbing
- Aliens (drones, runners) and mantises climb a wall of up to 4.6 m by themselves.
- The infected cannot. When there is no way to their prey, or it is out of their reach, they press against the wall, the ones behind step on them and the heap grows until somebody reaches the edge. In the tests, three do not get over 3.2 m and 36 do.
- It does not work on TOWN, BIG CITY and the maps with construction or HIVE WORLD, where paths and walls follow other rules.

## What the squad plants
| Thing | How it goes off | Effect |
|---|---|---|
| C4 | `Backspace` | 7.5 m, 430 of damage |
| Incendiary charge | `Backspace` | 4 m, 90 of damage, and burning fuel |
| Gas charge | `Backspace` | A cloud of toxin over poison |
| Claymore | A hostile passes within 4 m in front of it | Steel balls up to 13 m in front, 260 of damage up close |

An explosion nearby sets off any of them. The charges do hurt your side; the steel balls of a claymore do not.

A sentry gun has 250 rounds, 260 of health, a reach of 30 m and 11 of damage per shot. There can be eight. Hostiles attack it. Packed again it keeps its rounds, but not its damage: it comes back whole. The shop sells rounds for one that is in the backpack.

## Trying it
`sandbox/environment_tour.txt` captures everything. Commands: `spill`, `torch`, `explode`, `cripple`, `hazards`, `plant`, `deploy`, `pack`, `detonate`, `gadgets`, `quiet` and `horde` (`help` explains them).
