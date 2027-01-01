# Controls

The game opens on the main menu: `PLAY` (every map), `MY MAPS`, `LABS`, `SETTINGS` and `EXIT GAME`. During a battle, `Esc` opens the pause menu, which also has `RESTART BATTLE`, `MAP EDITOR` and `MAIN MENU`. The bar at the bottom of the screen reminds you of the main keys.

In the menus: `W` / `S`, arrows, wheel or mouse to choose, `A` / `D` or left and right to change a value, `Enter` or click to confirm, `Esc` to go back. What would lose a battle or the changes of a map asks first.

In [CPU Assist builds](docs/CPU_ASSIST.md), use `Esc` → `SETTINGS` → `CPU ASSIST` and the left or right
arrow to choose OFF (default), AUTO or ON. This applies to every map and both labs
in either graphics mode. AUTO periodically compares frame times with and without CPU culling.

## Audio
In the menu, press `M` to toggle the music. In `SETTINGS`, select `SOUND` and use the left and right arrows to change master volume, or press `Enter` to mute or restore all sound.

## Devonian Reef

Choose **DEVONIAN REEF** under **PLAY**, or start the game with `devonian`. Swim to the Coral Shelf, Crinoid Garden and Ammonoid Channel to complete the reef survey.

| Action | Control |
|---|---|
| Turn the camera | Mouse |
| Swim relative to the camera | `W` `A` `S` `D` |
| Rise / dive | `Space` / `Left Ctrl` |
| Burst swim | Hold `Left Shift` |
| Snap the jaw | Left click |
| Pause and release the mouse | `Esc` |

## On foot
| Action | Control |
|---|---|
| Move (relative to the camera) | `W` `A` `S` `D` or arrows |
| Sprint, for about 8 s | Hold `Shift` |
| Walk instead of running, on or off | `Caps Lock` (in the command view, for the selected soldiers) |
| Jump, also over barriers and sandbags | `Space` |
| Climb onto crates, cars and low roofs | Hold `Space` in front of something up to 2.9 m tall (3.4 m if you are already jumping) |
| Crouch | `X` (again to stand up) |
| Prone | `Z` (again to stand up) |
| Stand up when crouched or prone | `Space`, `Shift` or the same key |
| Line up the squad at the closest door (or the one under the cursor), and again to breach and clear the room (TOWN and HOSPITAL SIEGE) | `O` |
| Stick to the wall or the low cover in front of you, and leave it | `Left Ctrl` (walking away, sprinting or jumping also leaves it) |
| Dash | `T` (not in the labs) |
| Lift a crate, a drum or a piece of furniture placed with the editor, and set it down | `E` in first person, `Y` in any view (in PHYSICS LAB, `E`) |
| Drag a wounded or a body by the vest, and let it go | `E` / `Y` (tap) |
| Carry a wounded or a body over the shoulder, and set it down | Hold `E` / `Y`, then tap |
| Load the wounded you carry in a medical vehicle | Tap `E` / `Y` next to it |
| Treat a wounded soldier | Hold `H` |
| Send a selected soldier for a wounded | Right click on the wounded (`F` in first person) |
| Toss what you carry close by, or throw it | Left click, or hold it for up to 0.9 s and let go |

| Stance | Speed | Spread and recoil | Target for enemy rifles |
|---|---|---|---|
| Standing | Normal | Normal | Full |
| Crouched | Slow | 30% less moving, 35% still | 35% less |
| Prone | Very slow | 50% less moving, 58% still | 65% less |

| Pace | Speed | What it does to the breath |
|---|---|---|
| Walk | 1.5 m/s | Comes back quickly. Heard up to 3 m |
| Run | 3.55 m/s | Comes back slowly. Heard up to 8 m |
| Sprint | 5.45 m/s | Runs out in about 8 s. Heard up to 13 m |

Without breath the blue bar turns red: nobody sprints until it is back to 30%, and they run slower. It works the same for the squad and for enemy riflemen. Firing drops a sprint to a run.

Standing still, crouched or prone, also raises damage: a little with rifles and much more with scoped rifles and machine guns (up to 85% less spread and 25% more damage lying down with a sniper rifle). See [docs/TACTICS.md](docs/TACTICS.md).

Behind sandbags, crates or walls the HUD shows `COVER` and how much of you they hide from the closest enemy; crouch to hide more. Low cover also stops bullets, and you can shoot over it.

### Leaning and cover
Stuck to cover you stay hidden and slide along it with the movement keys. Aim (right button, or the left one to fire at once) to come out, and let go to hide again:
- **Low cover** (sandbags, barriers, crates): you crouch behind it, rise to shoot over it and duck back.
- **A tall wall**: you keep your back to it. Near one of its ends you step to the corner and lean out of it.

In first person `Q` and `E` lean to the left and to the right, with the sights up or stuck to a wall. Only what comes out of the wall can be hit: less than half of the body.

Nobody lifts what they stand on, and stacked crates hold whoever climbs them. Something hard that you throw hurts by its weight and speed; food hardly does, but its noise takes the hostiles there.

What you carry weighs: up to 45 kg, and the heavier it is, the slower you walk and the shorter it flies. The HUD shows the weight of what is in front of you. With something in your hands you cannot shoot, run or dash. Bodies up to 125 kg go over the shoulder and up to 175 kg can be dragged; dragging is slower, but it leaves one hand for a pistol. A thrown crate, drum or body hurts whoever it hits, and wherever a crate or a drum stops it is as solid as before: it gives cover and blocks the way.

The original hero remains revivable while a squad member can fight. If you fall, crawl to safety or press `V` and choose a rescuer. A medic or another teammate can revive you. If a different soldier dies under direct control, command passes to a survivor. Losing the last combat-capable squad member ends the battle. Mission objectives still apply.

Some hostiles leap and throw you down. The more there are on top, the heavier they are and the harder they landed, the longer it takes to throw them off; companions free you by killing or shoving them.

The wounded are never thrown. They bleed for 28 s, about three times slower out of the line of fire; then the heart stops (white cross) and there are 20 s left to start it again. What `H` does depends on them and on your backpack:
- **No pulse**: the **defibrillator** starts the heart in 2.5 s and needs 8 s to charge again. A medic without one needs 9 s of chest compressions. Anybody else only wins time.
- **Wounded**: **adrenaline** raises them in 1.2 s and gives them 12 s of extra speed. Without it, a medkit or bandages, or the hands of a medic.

Medics carry a defibrillator (not in 1944) and 3 doses of adrenaline, which they get back after each wave. Medical vehicles are the ambulances, also the ones parked in the street, the Black Hawk, the V-22 and the dropship: they treat whoever is inside, who gets off when fit.

`X` and `Z` are vehicle keys when there is one next to you or you are driving it.

## Stealth and view
| Action | Control |
|---|---|
| Stealth for you and the squad, on or off | `U` |
| Show what you and the selected soldiers see, and how far your steps are heard | `M` |

Unseen, the squad crouches and holds its fire until somebody is found. The ground shows the cone of view of each enemy: pale, orange if it suspects and red if it has seen you. Darkness, crouching and moving slowly help; the flashlight, running and shooting give you away. Leaving stealth reveals you. A hit on somebody who suspects nothing does double damage, and triple up close. These keys do nothing in the labs, where `U` belongs to the experiments.

`Esc` → `SETTINGS` → `ENEMIES` regulates what they see and hear, and turns on or off the stalker (a creature that hunts you by its senses, off at first) and the infection by bites (on at first). Left and right change a value. See [docs/ENEMIES.md](docs/ENEMIES.md).

If an infected bites you, use a medkit from the inventory (`I`) or stay close to a medic: early it cures, late it only buys time.

## Camera
| Action | Control |
|---|---|
| First person, over the shoulder (mouse and right click work as in first person) and free third person, on every map | `C` |
| Look in first person, up to the sky | Mouse |
| Turn and look up in third person | Right click + drag |
| Turn in third person | `Q` / `E` |
| Zoom (third person) | Mouse wheel |
| Command view | `V` |

## Combat
| Action | Control |
|---|---|
| Aim | Mouse |
| Fire | Left click |
| Sights (first person) | Right click (hold `Shift` while aiming to steady breath) |
| Cycle fire mode (Auto / Burst / Semi) | `.` (or `K` outside construction maps) |
| Reload, if you have a magazine left for that weapon | `R` |
| Take what is on the ground, or search a body | `H` |
| Inventory | `I` |
| Cycle combat displays (Tactical, Suit, Wrist) | `F8` |
| Throw a grenade | `G` |
| Choose what `G` throws: hand grenade, smoke or stun (the flashbang and the breach charge, only with `Q` or the inventory) | `Ctrl` + `G`, `Q`, or use it in the inventory |
| Knife strike, which pushes back | `F` (in first person, only with no soldiers selected: with them it is an order) |
| Quick-select wheel (weapons, grenades, tools) / quick-swap weapon | Hold `Q` / tap `Q` (on foot, not aiming/leaning) |
| Choose a weapon | `1` to `9` and `0` |
| Bring the eye closer to the sights, or back, with any weapon without a scope (while aiming; over the shoulder it goes to look through them) | Mouse wheel |
| Switch between the two zooms (sniper rifle, while aiming through the scope) | Mouse wheel |
| Shop | `B` or `Tab` |
| Throw off whoever holds you down | Tap `Space` |
| Crawl while you lie wounded | `W` `A` `S` `D` |
| Give up while controlling a wounded non-hero soldier | Hold `R` |
| Start again after dying | `R` or `Enter` |

| Key | Weapon | Price |
|---|---|---|
| `1` | Pistol | You already have it |
| `2` | Submachine gun | 100 |
| `3` | Assault rifle | 220 |
| `4` | Flamethrower | 340 |
| `5` | Machine gun | 500 |
| `6` | Shotgun (9 pellets, close range) | 160 |
| `7` | Grenade launcher (6 rounds, explodes on contact) | 420 |
| `8` | Missile launcher (1 round, follows the enemy in front of it) | 650 |
| `9` | Revolver (6 rounds, hits hard) | 140 |
| `0` | Sniper rifle (5 rounds, 4x and 10x scope) | 480 |
| `5` | Gatling: takes a moment to spin up before firing | 900 |
| `4` | Plasma rifle: each shot burns the area around where it hits | 780 |
| `3` | Smart gun: aims by itself and marks enemies with red boxes | 850 |

The last three are bought in the shop and share a key with another weapon: if you have both, pressing it again switches between them.

On OMAHA BEACH the same keys carry weapons from 1944:

| Key | Weapon | Price |
|---|---|---|
| `1` | Colt M1911; again, captured Luger | You already have it, and 60 |
| `2` | Thompson M1A1; again, captured MP 40 | 120 and 110 |
| `3` | M1 Garand; again, captured Kar98k | You already have it, and 90 |
| `4` | Flamethrower | 340 |
| `5` | BAR M1918 | 320 |
| `6` | M1897 shotgun | 180 |
| `7` | M1 carbine | 140 |
| `8` | M1A1 bazooka | 480 |
| `9` | Captured MG 42 | 600 |
| `0` | M1903 Springfield with scope | 420 |

The shop on that map also has naval fire on the nearest nest or cannon (260) and a smoke screen (90), instead of drones and goggles.

You start with 3 hand grenades and carry 6 at most; each wave gives you one and the shop sells 3 for 60 gold. You also start with one smoke grenade and one stun grenade (on OMAHA BEACH, two of smoke), and each wave gives you one of them, up to 3 of each. Nobody sees through the smoke, neither the enemy nor your squad: it lasts about 16 seconds. The stun grenade stops for up to 5 seconds the enemies that see it go off within 9 meters, and they forget who they were after; it does nothing to machines, and in first person it blinds you too if you look at it. The soldiers of the squad stab and push back whoever gets close to them on their own, and then keep firing. While nobody controls them, they reload by themselves and never run out of ammo; enemy soldiers have to reload too. In the command view, your character also defends itself.

## Field displays and maps

Press `F8` during play to switch displays for this session. Tactical places the weapon at the lower left. Suit projects the weapon readout beside the soldier when the camera has space. It returns to the edge in first person or command view. Wrist groups the readouts at the upper left.

In the map browser, click a category or use `A` and `D` or the left and right arrows. Choose ALL to see the full list again.

## Inventory (`I`)
Every unit has a backpack of 10 by 7 cells: yours, those of the squad, and those that enemy soldiers and some of the infected leave when they die. Each thing takes up cells and weighs. With more than 40 kg on, a unit cannot run or dash and walks slower. The battle stops while the screen is open.

| Action | Control |
|---|---|
| Open or close | `I` (`Esc` also closes) |
| Assign weapons, tools or grenades | Weapons `1` to `4`, tools `1` to `3`, grenades `5` and `6`, or click a slot |
| Equip or swap armor | Double click armor (click ARMOR with nothing selected to unequip) |
| Move something inside a backpack, or to the other one | Drag |
| Turn it while you drag | `R` |
| Pass it to the other side | Right click, or `F` |
| Take the weapon in hand, heal or refuel | Double click, or `Enter` |
| Leave it on the ground | `X`, or drag it out of the screen |
| Take everything from the other side | `T` |
| Next unit of the squad / next body, bag or soldier at hand | `A` `D` / `Q` `E` |

The category tabs highlight matching items across both packs. Everything stays in its original cells and remains usable. Choose ALL to remove the highlight. When no other pack is nearby, the right panel shows an item preview and weight by category, including worn armor under gear. Click an item to pin it, then move the pointer across the preview to turn its 3D model. Items with a flat illustration do not rotate. Hover to inspect an item. The selected item stays marked for the action buttons.

In the command view, `I` opens the backpack of the selected soldier, or shows the bag or body under the cursor. From far away you can only look: somebody has to go there to take things.

- **Magazines**: what you control spends them. `R` puts in the fullest one and keeps the rounds left in the old one. Pressing `Enter` in the shop on the weapon you have in hand buys 3 more; each wave gives you 2.
- **Weapons**: a new one needs room. Nobody alive can be left without a weapon, and the soldiers you do not control only fire weapons with bullets.
- **Defibrillator** and **adrenaline**: see [On foot](#on-foot). Using adrenaline on yourself fills the stamina, heals 15 HP and gives 12 s of extra speed.
- **Bandage** (25 HP), **medkit** (70 HP) and **ration** (stamina and 10 HP). A medkit in the backpack of a wounded soldier raises them.
- **Food**: water, canned food, bread, bananas and apples recover part of the stamina (100, 60, 50, 40 and 25%, in that order) and 2 to 8 HP. On TOWN there is some on the tables and the tills.
- **Jerry can**: 20 liters, half a tank. Used next to a vehicle it fills it; anywhere else it pours fuel on the ground. It can also be thrown (see [Explosives](#explosives-sentry-guns-and-fuel)).

There are weapons, supplies and jerry cans around the start of every map, except on OPEN SEA and in the labs.

## Flashlight, goggles and bodycam
| Action | Control |
|---|---|
| Turn the flashlight on or off: yours and those of the selected soldiers | `L` |
| Cycle through the goggles you bought (night, thermal, combat, none) | `N` |
| See through the bodycam of the selected unit or the first one; again, the next one | `P` |
| Leave the bodycam | `V`, `C` or `Enter` |

Your flashlight turns on by itself on dark maps; the squad's start off. In the command view, `L` is only for the selected ones. The night vision goggles cost 180 gold, the thermal ones 320 and the combat visor 450, and they work for every soldier you control. The combat visor also lets you see in the dark and points out each enemy. While you look through a bodycam your character stays still. In the labs these keys belong to the experiments.

## Squad
| Action | Control |
|---|---|
| Select soldiers | `Ctrl` + click or drag |
| Add to the selection | `Shift` with the above |
| Select all / none | `F1` / `F2` |
| Send them somewhere | Right click (in first person, `F`) |
| How the squad follows you: by bounds (it keeps its cover and runs to the next one when you get away), stay, or close (step by step) | `F4` |
| How far you get before it moves: 15, 20 or 25 m | `Shift` + `F4` |
| Have them follow you again | `F3` (the selected ones, or everybody if nobody is selected) |
| Take direct control by rank | `C` |
| Take control by proximity to the selection center | `Enter` |

Press `V`, select soldiers, then press `C` to control the highest-ranking available soldier in first person. The original hero takes precedence over other officers, then enlisted soldiers. Among tied candidates the current soldier keeps command if selected. Otherwise the soldier nearest the group center leads. Only the other selected soldiers follow. Unselected soldiers keep their orders or hold position. Use `F3` to call them back.

Each soldier keeps their own health, weapons and grenades. Gold and experience are shared. Select the hero and press `C` to return to them after revival. With no squad selection, `C` cycles the camera views.

### Orders without leaving your view (`J`)
Works in first person, over the shoulder and in the free third person, and the game does not stop. While it is on, the left button is for orders and not for shooting.

| Action | Control |
|---|---|
| Start or end | `J` (in first person and over the shoulder, the right button also ends it and raises the weapon) |
| Select a marine, or let them go | Left click on them |
| Give the order that is marked | Left click on a place, a door, a console, something on the ground, a wounded, an enemy or a vehicle |
| Choose another order for the same thing | Mouse wheel |
| Crouch / lie down the selected ones | `X` / `Z` (again to stand up) |

| Pointing at | Orders |
|---|---|
| The ground | Go, run, go crouched, go prone, follow me |
| A selected marine | Let go, stand up, crouch, lie down, stay, follow me |
| A door | Open, close, weld shut, cut the weld, hack the lock, barricade |
| A console | Use it |
| Things on the ground, or a body | Take ammo, take the weapon (and use it), take everything |

With nobody selected, whoever can do the job and is closest goes. Welding needs a welder: in HOLLOW STATION the SMG marine has one, and there is another in the barracks. Locks can be hacked once there is power, in 7 s; those that the command sealed cannot. After a job they go back to where they were.

By themselves, soldiers short of ammo (one spare magazine or less, or two and the one in the weapon under 40%) take the magazines that they see on the ground when it is calm. Without a single round they also take a weapon.

## Command view (`V`)
| Action | Control |
|---|---|
| Select soldiers, your character or vehicles | Click or drag |
| Send, or board a vehicle | Right click without dragging |
| Place the selected soldiers and say where they look | Right click on the place, drag and release |
| Focus fire on an enemy | Right click on the enemy |
| Queue waypoints (up to 4) | `Shift` + right click |
| Attack-Move (walk and aim at contacts) | `Alt` + right click |
| Save / select control groups 1–5 (double-tap to center) | `Ctrl` + `1`–`5` / `1`–`5` |
| Cycle firing posture (Auto / Aim / Hip) for selected | `T` |
| Cycle rules of engagement (Free / Return / Hold Fire) | `R` |
| Have them advance standing and running | Double right click on the place |
| Crouch the selected soldiers | `X` (again to stand them up) |
| Selected soldiers prone | `Z` (again to stand them up) |
| Take control of the selected unit, including a vehicle | `C` or `Enter` |
| Have the camera follow the selection | `F` (again, or moving the camera, releases it) |
| Hold position, keeping the cover they have | `H` |
| Let them go up to closer cover on their own, or not | `Shift` + `H` |
| Move the camera | `W` `A` `S` `D`, arrows or push the mouse to the edge |
| Turn the camera and look up, up to the sky | Middle button + drag, or right click + drag with no soldier selected |
| Turn the camera | `Q` / `E` |
| Zoom in toward the cursor / zoom out | Mouse wheel |
| Go back to your character | `Space` |
| Show one floor less / one more of the buildings (TOWN) | `Page Down` / `Page Up` |
| Load or unload the selected vehicle | `Z` |

Select soldiers in command view and press `H` to hold their position. The `STAY` order keeps their current fire rule. Press `R` to cycle the selected soldiers together.

| Rule | When the soldier fires |
|---|---|
| FREE | On a visible target, unless stealth requires silence |
| RETURN | For four seconds after a near miss or six seconds after taking damage |
| HOLD FIRE | Never. This also stops automatic fragmentation grenades. Soldiers can still shove an attacker. |

A single right click sends the group forward. Against riflemen they take turns moving and covering each other. `SUP` marks covering fire and `ADV` marks a move to intermediate cover. Heavy fire can divert a soldier to nearby shelter without cancelling the order. Use `Alt` + right click for a walking approach in the open, or double right click for a direct run.

On OMAHA BEACH, right click the sand just behind the stopped Sherman to use its armor. The blue markers show where soldiers can shelter and step out to shoot. Clicking the vehicle itself orders boarding. When it drives away the old positions lose their protection.

With soldiers selected, silhouettes next to the cursor show where each one would go, in which posture and how much of the body it would hide. The color is the kind of cover:

| Color | Cover |
|---|---|
| Amber | Low: it only hides whoever lies down |
| Green | Medium: on their knees, and they rise to shoot over it |
| Blue | High: standing behind it, and they step out by its end to shoot |
| White | None: in the open |

Hold the right button and drag to choose where they look: they take the cover that protects them from that side, and the rest form rows facing it. Back at the start, or without dragging, it is a plain order. With `Shift` the place is added to the route, without a side. Whoever is driven away from the place that you chose (a grenade, something that bites, shelter on the way) goes back to it. They leave it for good only with another order, if they are flanked under fire or if the cover is gone.

They crouch, stand up and lie down by themselves in combat; a posture that you give them is kept until you stand them up.

With one right click, crouched or prone soldiers advance in that stance. They stand up by themselves if they are called back (`F3`), if they board a vehicle or if they go to heal somebody.

## HOLLOW STATION
| Action | Key |
|---|---|
| Open or close a door (green lamp: open, amber: shut, red: locked) | `E` |
| Work a panel or take the core | Hold `E` |

Nobody sees through the walls here: creatures only know what they see and hear, and shots bring the closest ones. While nobody has seen them they stalk, travel between rooms through the holes in the walls and hang from the ceilings. The motion detector still shows what moves behind a wall.

Start the generator, lift the quarantine from the control room, take the core from the dig and reach the lift before the station burns. Each marine who gets to the lift with you is worth 250 gold.

## THE VAULT
| Action (in the breacher exosuit) | Key |
|---|---|
| Walk | `W` `A` `S` `D` |
| Cannon | Left mouse button |
| Flamethrower | Right mouse button |
| Rocket | `G`, `F` or middle mouse button |
| Weld the hull, while there is gas | Hold `R` |
| Work a panel | Hold `E` |
| Get out, and back in when you are next to it | `X` |
| Shop | `B` / `Tab` |

Whatever else you press does nothing until you are out of it. A suit that you leave stays where it is, with its hull and its ammunition; take it to the lift, or it is left behind. The hull takes every blow; without hull the suit breaks and you go on with a rifle.

Take the lift down, burn or shoot what grows over the three valves so that the steam opens the gate, and go through. You do not keep the suit for the whole mission: on foot the usual controls are back.

Four marines come with you for the whole mission, and you start with 600 gold to spend in the shop. Find the smart gun, kill the queen and cross the bridge between two jets of steam to reach the dropship within 80 s. If you die on foot you start again from the cave. Leaving is worth 3000 gold, and 250 more for each marine on their feet.

## Buildings (TOWN)
| Action | Control |
|---|---|
| Enter, climb the stairs and go out to the roof | Walking |
| Send the selected soldiers to a roof or a floor | Right click on the roof or the floor |
| Send the selected soldiers to the windows of a floor, one at each | Right click on a window of that floor |

In third person, the floors above you are not drawn while you are inside. In the command view they are hidden with `Page Down`, so you can select soldiers and send them to a floor inside. From one floor above the ground upward, soldiers see 30% farther. Enemies climb the stairs too.

## Buildings (BIG CITY)
| Action | Control |
|---|---|
| Open or close a door, of the street or of a room | `E`, looking at it |
| Go in, and climb the stairs | Walking, through the door with a lamp over it |
| Call the lift, or go out to the roof and back | `E` or `Enter` where the text says so |
| Choose a floor in the lift | Type its number, `W` / `S`, the wheel or a click; `R` for the roof, which is the green button. `E` or `Enter` goes, `Esc` leaves |
| Send the selected soldiers to a flat roof | Right click on the roof (in first person, `F`) |
| Bring them down | Any order to the street, or `F3` |

The game waits while you choose a floor. Doors start closed, stop bullets and stay as you leave them while you are in the building; your soldiers open the ones on their way. Buildings with a sign of light have a bar, a disco or a night club on the street floor, with music and people, who hide when there are shots close by.

Soldiers sent to a roof go in by the door, are out of sight while they climb and come out on top; the taller the building, the longer it takes. They spread along the closest edge, see and shoot much farther from there, and nothing bites them. With `Enter` you can take control of one of them. The squad follows you in, up the stairs and in the lift. Houses, warehouses, the exchange and the glass tower have no flat roof. Enemies do not go into these buildings, and no orders can be given to a floor or a window.

## Cars, trucks and motorcycles (BIG CITY, WALL STREET, NEON SQUARE and TOWN)
| Action | Control |
|---|---|
| Get into a parked vehicle or one in traffic that has almost stopped, or get out when it is stopped | `Enter` (with no soldiers selected) |
| Accelerate / brake and reverse | `W` / `S` or arrows |
| Steer | `A` / `D` or arrows |
| Full brake | `Space` |
| Lights | `L` |
| Load or unload the squad | `Z` |
| Look around and up, up to the sky | Right click + drag |
| Camera over the hood or the handlebar | `C` |

After looking around, the camera goes back behind the vehicle by itself after 2 seconds, only if it is moving. The red rear lights turn on when braking and in reverse. In the command view, a vehicle sent with right click goes along the street, facing forward, and only reverses to position itself; it brakes for or dodges whatever gets in its way. Running someone over hurts them, depending on speed. Inside a car you can still be hit, but less than on a motorcycle. You cannot shoot while driving. The fuel is shown at the top: a tank lasts ten minutes at full throttle, and a jerry can fills half of it (see Inventory). When the game restarts, each vehicle goes back to its place.

## Construction (RED MESA and TERRAFORMATION)
| Action | Control |
|---|---|
| Enter or leave construction mode | `K` |
| Choose what to build | Mouse wheel |
| Place a structure; hold to place them in a row | Left click |
| Turn it | `R` |
| Dismantle the one under the cursor | `Del` or `Backspace` |
| Call the next wave without waiting | `O` |

You start with 1500 gold. The engineers (on TERRAFORMATION, the androids) go on their own to build and repair what you marked, and the bulldozers without a driver help them. The gates open for your side. Enemies that find no way through break what is in front of them. You can walk into the bunkers, barracks, armories and infirmaries: the armory gives ammo and grenades, the infirmary heals, and each new barracks adds two workers and three soldiers. The editor does not open on these maps.

On RED MESA and TERRAFORMATION you can also drive the bulldozer, the rover and the APC (`Enter`, like the cars) and fly the helicopters or the dropships (`X`, like on OPEN SEA). The turret of the APC and of the two tanks (the 1944 one waits on OMAHA BEACH; both are in `MY MAPS` and the editor) fires by itself at the closest enemy in sight when there is somebody inside; the tanks also fire a shell every 4 or 5 seconds, unless a friend is near the target. The big ship that brings the marines stays on the ground and cannot be flown.

## Vehicles (OPEN SEA)
| Action | Control |
|---|---|
| Get in or out | `X` |
| Load or unload the squad | `Z` |
| Move forward / brake or reverse | `W` / `S` or arrows |
| Turn | `A` / `D` or arrows |
| Move sideways (aircraft) | `Q` / `E` |
| Go up / down (aircraft) | `Space` / `Shift` |
| Fighters: take off or land (also on FORTRESS ISLAND) | `Shift` + `J` |

## Dropship and HIVE WORLD
| Action | Control |
|---|---|
| Load or unload the squad through the ramp | `Z` near the dropship or inside it |
| Go in | Walk up the ramp |
| Sit down, stand up or take the controls | `F` by a seat or in the cockpit |
| Open or close the ramp | `R` (only on the ground) |
| Get straight to the controls, or out | `X` |
| Fly | `W/S` forward and back, `A/D` turn, `Q/E` strafe, `Space` up, `Shift` down |
| Fire the fixed forward cannon from the pilot or copilot seat | Hold the left mouse button and aim with the ship |
| Leave the controls and walk around the cabin in flight | `F` |

For optional six-axis flight in HIVE WORLD, enter `voyage 6dof on` in the sandbox console. Once clear of the deck in space, use W/S for thrust, Q/E for sideways motion, Space/Shift for lift, A/D for yaw, Up/Down for pitch and Left/Right for roll. Use `voyage 6dof off` to return to standard flight. Autopilot, takeoff and atmospheric flight keep their usual controls.

The ramp closes by itself before taking off. On HIVE WORLD you start in the hangar of the big ship with ten marines: board a dropship, fly out through the mouth of the hangar and towards the planet. The game takes the ship through the atmosphere. To go back to orbit, climb over 330 m. The planet is different every time the game starts; `--planet N` repeats one. The swarms wait until you land.

## CHIMERA OUTBREAK
There are no new keys. The colonists and the marines land, and nothing attacks until somebody explores the excavation to the south. Then:
- The clouds of spores infect whoever stands in them. The bar over the bottom of the screen shows the infection of the player: past the middle it hurts. It goes down in clean air, and faster next to a medic. A soldier or a colonist whose infection fills up turns into a hostile, and the dead rise.
- The heart cannot be hurt until its five brood sacs are destroyed. When the heart dies, the waves end.
- Something lives in the lake: it comes out for whoever walks along the shore.

## CHIMERA EVOLUTION (main menu → `CHIMERA OUTBREAK`)
You are the organism. `Esc` closes the evolution menu, or opens the menu of the game. `Space` or `Enter` skips the opening.

### In a body (first and third person)
| Action | Control |
|---|---|
| Move, sprint | `W` `A` `S` `D` or arrows, `Shift` |
| Look | Mouse; the wheel moves the third person closer or farther |
| First or third person | `C` |
| Command view | `V` |
| Jump on land; under water, go up; at the surface, jump out | `Space` |
| Vault a window from either side | Move toward the pane and press `Space`. Hosts must break the glass first |
| Dive | `Ctrl`, or swim forward looking down. `Shift` + `Space` from below breaches the surface |
| Strike. An armed host in disguise shoots | Left button |
| What only this body does: lunge (Alpha, mutated host), leap (Leaper), grab or lunge (Abductor), spit spores (Spitter), charge (Brute), infect in secret (host in disguise) | Right button |
| Devour, grab alive, release, enter or leave the nest, change the fate of a prisoner. The screen says which one | `E` |
| Eat a corpse | Hold `E` |
| Go into somebody (Alpha); mutate (host in disguise) | `F` |
| Ability of the DNA | `Q` |
| Take the next body of ours | `T` |
| Back to the Alpha | `R` |
| Dig the nest, or a tunnel mouth | `N` |
| Go down to the nest or up to the surface | `Tab` |
| Evolution menu, and its rows | `B`, then `1` to `9` |

Whoever drags somebody alive only has to get to a tunnel mouth: the nest takes them. When the body under control dies, the player is back in the Alpha. Only the Alpha and the Leaper swim.

### Command view
| Action | Control |
|---|---|
| Slide, faster | `W` `A` `S` `D` or arrows, `Shift` |
| Turn, zoom | `Q` and `E`, wheel |
| Center on the selection | `Space` |
| Select one, several | Left click, drag a box |
| Add or take away | `Shift` + click or box |
| Everybody of the same kind | Double click |
| All, none | `F1`, `F2` |
| Save a group, call it | `Ctrl` + `1` to `5`, `1` to `5` (with the evolution menu closed) |
| Move, attack whoever is healthy, eat a corpse, regroup next to one of ours | Right click on it |
| Capture alive | `Shift` + right click on somebody, or `G` to change what the right click does |
| Send the closest one selected to dig a tunnel mouth | `N` |
| Regroup around the Alpha, stop | `H`, `X` |
| Go into the selected one, or the closest | `T` |
| Back to the body, back to the Alpha | `V`, `R` |

## Engineering, Doors, Barricades and NPCs (`PROVING STATION`)
| Action | Control |
|---|---|
| Open or close an unwelded door | `E` (with no tool active) |
| Weld / unweld a sci-fi door (`Shift` to unweld) | Equip **Welding Torch** (`Q`) and hold Left Click or `E` |
| Toggle a saloon door, hood or trunk | On foot, stand beside the panel and press **Backslash**. See [vehicle damage and field service](docs/VEHICLE_DAMAGE.md). |
| Repair a damaged vehicle or construction | Equip **Repair Kit** or **Welding Torch** (`Q`) and hold Left Click or `E` |
| Put out a vehicle, burning ground or a person | Buy a **Fire Extinguisher** (`B`, `GEAR`), equip it from the backpack (`I`, `Enter`) and hold Left Click or `E` close to the fire |
| Right an overturned vehicle | Hold `E` beside it with enough squadmates (or aim and press `J` → `RIGHT VEHICLE`), or push it with another vehicle |
| Barricade a window or wooden door (up to 4 planks) | Equip **Hammer** (`Q`, with **Wood Planks** in backpack) and hold Left Click or `E` |
| Order selected soldiers to weld, unweld, barricade or repair | Right click the door, window, vehicle or construction in Command view (`V`) |
| Talk to an NPC and recruit them (free, persuade, gold or item trade) | `E` near the NPC (`1` recruit, `2` intel, `3`/`Esc` leave) |
| Launch a test wave on `PROVING STATION` | `O` |

## Explosives, sentry guns and fuel
The shop sells them on its second page, and on PROVING GROUND you start with some.

| Action | Control |
|---|---|
| Choose among what you carry | `Shift` + `,` |
| Plant it, set up the sentry gun or throw the jerry can | `,` (or use it from the inventory) |
| Set off every C4, incendiary and gas charge | `Backspace` |
| Pick up a charge or a claymore, or pack up a sentry gun | `H` next to it, with nothing to loot and nobody to treat there |
| Send the closest selected soldier that carries it to plant it (command view) | `,` with the cursor on the place |
| Send a selected soldier to pick up what is under the cursor (command view) | `H` over it |

In first person, C4 sticks to the wall you look at. A claymore goes off by itself when a hostile passes in front. Legs that give way leave you crawling: `X` or `Space` kneels, `Z` lies down, and you can stand again after some seconds without being hit there, or at once with a medic, a medkit or bandages. What each surface and drum does is in [docs/ENVIRONMENT.md](docs/ENVIRONMENT.md).

## Menu, shop and cinematics
| Action | Control |
|---|---|
| Open or close the menu | `Esc` |
| Move around the menu or the shop | `W` `A` `S` `D`, arrows or mouse |
| Choose a map | `Esc` → `SELECT MAP`: a list with all the maps. Wheel, the bar on the right or arrows to scroll it; `Esc` goes back to the menu |
| Graphics settings | `Esc` → `SETTINGS` → `GRAPHICS`, `Enter`: left and right change a value, hold `C` to compare with the classic PHOTOREAL. See [docs/GRAPHICS.md](docs/GRAPHICS.md) |
| Accept or buy | `Enter`, `Space` or click |
| Skip a cinematic | `Space` or `Enter` |

## Map editor (`Esc` → `MAP EDITOR`)

On a custom map, open `UNITS → CIVILIANS` to place either civilian with an Idle, Walk, or Run preview. The neutral versions play their selected loop in place during the battle. Select a placed human unit and click its `PLAYER` row to cycle through `DEFAULT`, `PLAYER 1`, and `ENEMY`. Right-click goes back. Assigned civilians use the same squad or enemy behavior as other human units and choose a locomotion clip from their speed. To control a unit assigned to you, start the battle, select it in command view, and press `Enter`.

It does not work on BIG CITY, RED MESA or TERRAFORMATION. The bar at the top has the menu, `START`, `NEW`, `OPEN`, `SAVE`, `EXPORT`, `IMPORT` and what can be done with the selection; the panel on the right has a tab for each thing to edit. The line at the bottom says what the mouse does at each moment.

While you edit, the units stand still: they do not move, shoot nor get hurt. `START` wakes them up on the map as it is, saved or not, and `FINISH` puts everything back as it was. On foot the mouse is held to look around: use `F5`, `Esc` → `FINISH TEST`, or click `FINISH` in the command view (`V`).
| Action | Control |
|---|---|
| Change tab | `1` to `5`, `Tab` |
| Start the battle / finish it and come back to the editor | `START` and `FINISH`, or `F5` |
| Select / add to the selection | Click / `Shift` + click |
| Select several | Drag a box on the ground |
| Select everything | `Ctrl` + `A` |
| Move | Drag |
| Place | Click on the panel and click on the map, as many times as you want |
| Drop the tool, release the selection, menu | Right click or `Esc`, one step each time |
| Turn 45 degrees / the other way | `R` / `Shift` + `R` |
| Turn freely | `Q` / `E`, or `R` held and right drag |
| Enlarge / shrink (an object or the brush) | `+` / `-` |
| Snap to half a meter | `G` |
| Look at the selection | `F` |
| Copy, paste, duplicate | `Ctrl` + `C`, `V`, `D` |
| Delete | `Del` or `Backspace` |
| Undo / redo | `Ctrl` + `Z` / `Ctrl` + `Y` or `Ctrl` + `Shift` + `Z` |
| New, open, save | `Ctrl` + `N`, `O`, `S` |
| Camera | Right drag turns, middle drag or `W` `A` `S` `D` moves, wheel zooms |

## Your own maps (`Esc` → `MY MAPS`)

There are eight places. An empty one asks for size, terrain, ground and variant (`Left`/`Right` change them) and opens the editor on the new map. A saved one offers `PLAY`, `EDIT` and `START OVER WITH A NEW MAP`, which keeps the previous file as `.bak`. `NEW` and `OPEN` do the same without leaving the editor. The box at the top is the name of the map.

| Tab | What it has |
|---|---|
| `OBJECTS` | Structures that work (walls, gates, turrets, mines, barracks...), items to pick up, fire, smoke, lamps and every model, with a search |
| `UNITS` | Where you start, your squad, vehicles, enemies, nests that keep sending enemies, entries of the waves and spots to reach. With a unit selected: health, weapon, magazines, grenades and medkits |
| `TERRAIN` | Relief, textures, roads, lakes, rivers, sea, water level, waves and whirlpools. `F` paints the whole map |
| `SKY` | Weather in one click, time of day and how fast it goes by, sun, moon, light, clouds, fog, rain, snow, sand, ash, leaves, wind, lightning and season |
| `RULES` | Survival or mission, difficulty, building, text at the start, waves with their own mix of enemies, bosses and goals |

In `TERRAIN → WATER`, use `PLACE LOCAL WATER` to fill a basin at any elevation. The brush radius sets the footprint. Click the basin floor, then use `RAISE LOCAL WATER` or `LOWER LOCAL WATER` to adjust the surface in half-meter steps. Choose `NEW WATER COLOR` before placing a body, or apply it with `COLOR LOCAL WATER`. `GLOBAL WATER` controls the map-wide sea independently. In deep water on a custom map, hold `Space` to rise or `Ctrl` to dive.

Sliders are dragged. In the rows with arrows, the left half goes back and the right half goes on.

`EXPORT` leaves a copy in `maps/shared`, to send it to somebody; `IMPORT` lists what is in that folder and opens it in a free place.

`YOU START` is one per map: placing it again moves it. Without `WAVE ENTRY` the waves come from any place that can reach you; without a squad you get four soldiers.

## Labs (`Esc` → `LABS`)
| Key | PHYSICS LAB | WATER LAB |
|---|---|---|
| `K` | Explosion where you aim | Explosion where you aim |
| `P` | Rain of balls | Balls |
| `O` | Crates | Blocks |
| `L` | Ramp | Standard formulas or the author's |
| `U` | Orbit | Whirlpool |
| `N` | Gravity | Waves |
| `Y` | Ice | Current |
| `I` | Put still bodies to sleep | Put still bodies to sleep |
| `M` | Solver in C17 (the one it starts with) or in Rust | The same |
| `T` | Everything as new | Reset |
| `E` | Presses the button of a desk that you aim at (a shot does it too) | |

At the ZERO-G ARENA desk, use the minus and plus buttons to select 4, 8, 16, 32 or 64 ships. DRIFT launches them without flight assist. ASSIST launches a new fleet with damping. Look above the marked square to watch them bounce inside the arena. CLEAN removes the fleet.

PHYSICS LAB is 400 x 400 m with nine stations: zero-g arena, pyramids, ramp, orbits, rain, crash, crushing, ragdolls (people that a blast throws, that fall from high up or down some stairs, and that a shot knocks down) and grab (things of every weight to lift, throw and stack, and a wall that only a stack climbs; `TIDY UP` puts them back and `+` makes you stronger). Nothing starts by itself: each one has a desk with its green buttons to start, `-` and `+` for its amount, power, speed or height, `CLEAN`, which takes away what is loose, and `RESET`, which leaves it as new. The desk where you come in cleans or resets all of them, turns on slow motion or ice, and takes you to each station.

## MODEL LAB (`PLAY` → `MODEL LAB`)
| Key | What it does |
|---|---|
| `N` / `P` | Next or previous movement of the marines and the police officer |
| `O` | Next movement of the golem |
| `U` | Police car: siren, driving around the yard or parked |
| `K` | Speed: 1, 0.5, 0.25 or paused |
| `H` | Turntable, on or off |
| `E` | Opens or shuts the door in front of you (taxi, ambulance, fire engine and house) |
| `L` | Puts back the glass that was broken (shots and explosions break it) |
