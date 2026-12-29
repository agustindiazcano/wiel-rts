# Field service and small arms

## Implementation plan

1. Preserve sight alignment and test short presses, automatic fire and tactical smoke.
2. Track the source of each fire and check water coverage and rain exposure. Carry fire with loose objects.
3. Route bullets and blasts to ground vehicles. Apply mobility loss, armor and field repairs.
4. Build the first interactive cabin on the Saloon chassis. Verify its doors, service panels, lights and glass at PROVING STATION.
5. Port the cabin features to the rest of the fleet model by model. Background traffic, convoy vehicles and moving panel collision still need integration.

## How to try it

Open PROVING STATION (`map station`). West of the center, the blue saloon, Humvee and tank face north (+Z). The damaged APC is to the east. The starting pack includes a repair kit. On foot, stand beside the front or rear door, hood or trunk of the saloon and press **Backslash** to toggle that panel. Each of the four doors has its own window. The windshield and rear glass can also break. Brake lamps light on braking and in reverse.

Shoot a tire from the side. Try accelerating and turning, then stop, get out and select the **Repair Kit** with **Q**. Hold left click or **E** within reach. Leaving pauses the job. Partial work stays on the vehicle. The welder and squad engineers can also perform repairs.

Run `sandbox/garage_tour.txt` for the camera positions. The sandbox command `garage` reports hull points, tire and glass masks, open panels and remaining work. `garage open` and `garage close` operate all saloon panels.

Use `garage tire` and `garage pane` to send a pistol round through the normal bullet path at the first saloon. The console prints bit masks. A value of 2 means one damaged part on the positive X side.

## Damage rules

These numbers are tuning values for the game. Bullet damage uses the shot after range falloff. Blast strength falls linearly with distance from the nearest point of the vehicle box.

| Vehicle | Hull HP | Bullet loss to hull | Blast loss |
| --- | ---: | --- | --- |
| Saloon | 240 | 65% | Full |
| Humvee | 360 | 24% of damage above 48 | 52% |
| APC | 500 | Immune | 39% |
| Tank and 1944 medium tank | 900 | Immune | 72% of strength above 120, or 140% from the rear |

A grenade of strength 130 against the hull costs the Humvee 67.6 HP and a tank 7.2 HP from the front. A direct rocket of strength 260 costs a tank 100.8 HP from the front or 196 HP from behind. A wreck at zero HP cannot drive, fire its mounted weapon or be repaired in the field.

- Tire hits use the local axle centers and wheel radii. A flat multiplies speed and acceleration by 0.61 and reduces steering. Tracks do not puncture. Armor can protect the hull while leaving tires exposed.
- Damage at the front can disable the engine. Each hull point lost there adds 1.4 points of engine work up to 110. Full engine damage stops propulsion.
- The kit completes 55 work units per second. It spends 1.5 seconds per flat, then 0.5 seconds per broken pane, then up to two seconds on the engine and finally one second per 55 missing HP. A welder does 35 units per second and a squad engineer does 42.
- The detailed cab is the first implementation on the drivable Saloon chassis. Panels pivot visually and the vehicle keeps its driving collision box. Other chassis retain their own body meshes. Moving background traffic and scripted convoys use separate systems.

## Fire and concealment

Smoke grenades and the Normandy screen interfere with enemy sight and squad target selection. Smoke does not stop rounds. Decorative exhaust, blast puffs and individual fire particles do not create a tactical screen.

A water pool must cover the ordinary fire disk. A small splash at the center of a large fire is insufficient. Exposed fires up to 1.5 m in radius go out in rain after their radius divided by rain intensity in seconds. Burning fuel spills and fuel drum fires burn through water. Loose objects carry their flame as they move and give off steam when extinguished. Map scenery with permanent smoke emitters is separate from gameplay fire.

## Shooting

Self-loading pistols, the Garand, M1 carbine and select-fire rifles and SMGs in semi mode respond to each fresh press, up to one shot per simulation update. A held button cannot repeat a semi shot. Reloads, pump and bolt actions, revolvers and launchers keep their timing. The first shot has a narrower cone in first person. Rapid fire builds dispersion and lift, and pauses let both settle. Zoom and sight alignment are unchanged.
