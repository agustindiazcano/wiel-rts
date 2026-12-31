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

## Vehicles that burn

The state of each vehicle is in `vehicles/fire.rs` and what happens around it in `hazards/motors.rs`. Aircraft and boats are left out.

- **Heat** adds up and goes away at 0.12 per second. At 1 the vehicle catches fire. Tanks and the APC take five times as much.

| Source | Heat |
| --- | --- |
| Flamethrower | About two seconds of flames on it |
| Standing over burning ground | 0.6 per second |
| Another vehicle burning beside it | 0.26 per second |
| Melta gun, incendiaries and burning blasts | At once: 0.25 or more each |
| Explosion | The share of the hull that it takes away |

- A hull at zero HP catches fire too: it no longer blows up on the spot.
- **With fuel** (over 3%) it blows up once, 8 to 12 seconds after the first flames, with radius 6.5 m and strength 240, and leaves burning fuel. It can light what stands next to it. **Without fuel** it burns out in 20 seconds without a blast.
- While it burns, it cannot be driven off by orders, repaired or boarded. The engine lasts five seconds.
- The squad gets out as soon as it slows down. The player reads the seconds left and decides when to leave: the blast throws the player out, and it kills.
- Soldiers on foot keep 7 m away if it is going to blow up.
- Water that covers all of it puts it out at once, also a river or the sea. The **fire extinguisher** takes 1.6 seconds at the beginning and up to 4 later; a fire half put out grows again. It also works on burning ground and people. A full one lasts some 8 seconds.
- A car parked on the map becomes a vehicle like the others when fire or a blast reaches it.
- What was saved can be repaired. A burnt wreck cannot.

`garage burn` lights the saloon, `garage fuel 0-100` sets its tank and `garage` says how long is left. `sandbox/vehicle_fire_tour.txt` captures the fire and `sandbox/extinguisher_tour.txt` the warning, the extinguisher and the shop.

## Vehicles that roll over

Rollover physics live in `vehicles/rollover.rs`. Each wheeled or tracked vehicle has a mass (`kilos`) and a center-of-mass height (`cg_height`); its Static Stability Factor (`half_width / cg_height`) decides how easily it tips.

- **Crashes**: collisions between vehicles exchange momentum by mass. A heavy vehicle or high-speed side impact launches a lighter vehicle into a roll; a tank (60,000 kg) barely slows when T-boning a saloon (1,500 kg).
- **Explosions**: `Vehicles::blast` applies an inverse-mass impulse. Nearby rockets or fuel blasts flip light cars, vans and motorcycles onto their side or roof while leaving heavy tanks upright.
- **Slopes and fast turns**: steep side slopes beyond the stability angle tip a vehicle downhill; tall vans, ambulances, trucks and buses can also roll in a sustained full-lock turn at high speed.
- **Resting and cover**: an overturned vehicle settles flush on its side or roof (matching its rotated bounding box in `World::hulls` and `World::shields`), so infantry can take cover behind it. It cannot be driven or boarded, squad passengers bail out when it slows, open-seat riders are thrown immediately, and it can still catch fire and explode if it has fuel.
- **Righting**: on foot, hold `E` beside an overturned vehicle with enough nearby people (1 for a motorcycle, 2 for a car/SUV/van, 3 for a Humvee, 4 for a truck/bus; the Breacher Exosuit counts as 2), or order the squad with `J` (`RIGHT VEHICLE`). Heavy armor (> 14,000 kg) or any overturned vehicle can also be flipped back onto its wheels by pushing it with another vehicle.

`garage flip` rolls the saloon onto its side, `garage flip roof` onto its roof, and `sandbox/vehicle_rollover_tour.txt` captures both poses and overturned burning in TOASTER and PHOTOREAL.

## Fire and concealment

Smoke grenades and the Normandy screen interfere with enemy sight and squad target selection. Smoke does not stop rounds. Decorative exhaust, blast puffs and individual fire particles do not create a tactical screen.

A water pool must cover the ordinary fire disk. A small splash at the center of a large fire is insufficient. Exposed fires up to 1.5 m in radius go out in rain after their radius divided by rain intensity in seconds. Burning fuel spills and fuel drum fires burn through water. Loose objects carry their flame as they move and give off steam when extinguished. Map scenery with permanent smoke emitters is separate from gameplay fire.

## Shooting

Self-loading pistols, the Garand, M1 carbine and select-fire rifles and SMGs in semi mode respond to each fresh press, up to one shot per simulation update. A held button cannot repeat a semi shot. Reloads, pump and bolt actions, revolvers and launchers keep their timing. The first shot has a narrower cone in first person. Rapid fire builds dispersion and lift, and pauses let both settle. Zoom and sight alignment are unchanged.
