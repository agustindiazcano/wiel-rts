# Gameplay expansion backlog — vehicles, equipment and direct control

Date: 2027-01-01 | Baseline: `main@fb1f08c4a285778754e07a11611cfd1ffc300084`.

All entries are **Proposed**, not implemented or benchmarked. IDs are stable. Change status to Prototype / Verified / Deferred only with a branch, evidence and an explicit decision. Difficulty: S = mostly existing systems; M = meaningful game integration; L = new subsystem or risky integration. Priorities (P1–P3) are recommendations, not delivery commitments. See [structures and world expansion](GAMEPLAY_STRUCTURES_BACKLOG.md). Keep models original or rights-cleared; no engine duplication.

## Recommended first playable slices

| ID | Concept | Priority | Size | Existing foundation / unique play |
|---|---|---|---|---|
| V01 | Armed light utility vehicle | P1 | S–M | Humvee + Mount; player-controlled gunner, AI driver |
| V02 | Remote ground scout (UGV) | P1 | M | Drones::eye, Nav, gear; explore dark interiors without moving the marine |
| V03 | Mobile rocket-support truck | P1 | M | RocketTruck/RocketPod and Flak::salvo; selectable support, not a second scripted battery |
| V04 | Attack helicopter | P2 | M | Vehicle flight, Little Bird, ordnance; pilot and sensor view |
| V05 | Infantry fighting vehicle | P2 | S–M | APC + Tank mounts; transport and sustained support |
| V06 | Heavy industrial combat walker | P3 | L | Exosuit; new leg motion and contacts required |
| V07 | Armored engineering vehicle | P2 | M | Dozer, crew, rollover; clear light rubble and recover vehicles |
| V08 | Tracked snow rescue vehicle | P2 | M | Ground handling, Antarctica ice and wounded transport; terrain access |
| V09 | Amphibious personnel carrier | P3 | L | Boat, wheeled chassis, local water; transitions need a separate validation |
| V10 | Mobile field-service truck | P1 | S–M | Repair tools, fuel, inventory; a mobile logistics point |
| V11 | Remote cargo/floodlight drone | P2 | M | Drones, gear, loot; recover a crate or light a room |
| V12 | Patrol/rescue boat variant | P2 | S–M | Boat handling, water, medical transport; rescue and extraction around islands |

## Vehicle slices and acceptance

- [ ] **V01:** Introduce an original armed utility variant. First prove manual mount aiming and firing with a driver/gunner split; keep existing automatic mounts as default. Extend APC and tank only after that slice works. Demonstrate enter/switch seats/exit, target selection, AI driver order, damage and reload behavior. Files: `vehicles.rs`, `vehicles/wheels.rs`, `models/chassis.rs`, `ids.rs`, `custom.rs`.
- [ ] **V02:** Start as an unarmed ground camera with light, battery, recall, remote-view handoff and safe owner behavior. Ground collision and small-clearance navigation first; no promise of arbitrary stairs or full 3D navigation. Demonstrate navigating a Hollow Station corridor, blocked route and return to marine. Files: `drones.rs`, `nav.rs`, `gear.rs`, `world/hollow.rs`.
- [ ] **V03:** Reuse the existing truck and pod meshes, projectile effects and salvo concept. Make a separate mobile vehicle and preserve the Fortress scripted batteries. Command-view gameplay order, finite abstract magazine, cooldown and visible feedback. Test moving, parking, cancellation and map reset. Files: `flak.rs`, `ordnance.rs`, `vehicles.rs`.
- [ ] **V04:** Add an original attack rotorcraft using existing flight controls and camera modes. Preserve clear pilot control and limited resources; test takeoff, landing and command orders. New model and mount integration are required.
- [ ] **V05:** Give the IFV a distinctive transport/support role rather than a more powerful APC; prove boarding, dismount and crew safety. The IFV model is already a redo item in `ASSETS.md`.
- [ ] **V06:** Prototype a heavier original walker separately in MODEL LAB; prove foot contacts, collisions and traversal before combat integration. Reuse `exosuit.rs` where justified; no claim that walker motion already exists.
- [ ] **V07:** Prove moving a small rubble object and recovering an overturned friendly vehicle. Prefer existing collision/repair interactions over a new general destruction solver.
- [ ] **V08:** Start from a tracked ground vehicle with medical seats and snow mobility; validate broken ice and recovery behavior rather than bypassing terrain hazards.
- [ ] **V09:** Prototype water/land state transitions in WATER LAB or a disposable custom map. No expanded gameplay until shoreline collisions, buoyancy and re-entry are stable.
- [ ] **V10:** Park beside a damaged vehicle; offer manual repair/refuel/limited supply refill using existing items. No simulated supply economy in the MVP.
- [ ] **V11:** Use an explicit player order and one cargo slot or floodlight; no autonomous logistics network in the MVP.
- [ ] **V12:** Reuse boat control with seats and rescue service; verify local-water handling only where supported.

## Weapons, tools and interaction

| ID | Concept | Priority | Size | MVP / reuse |
|---|---|---|---|---|
| W01 | Handheld charge-up rail emitter | P2 | M | Original charge-up energy weapon; distinct from existing Plasma/Melta and stationary rail turret; deterministic effects and useful feedback |
| W02 | Deployable mortar support | P2 | M | Ground placement and finite game rounds; reuse D-Day support/projectile systems where appropriate |
| W03 | Arc emitter | P2 | M | Reuse existing Arc/Tesla turret concepts; capped chain effects among visible fictional enemies |
| W04 | Cryogenic projector | P2 | M | Temporary slow/frozen game state; reuse harm and existing VFX hooks where suitable |
| W05 | Throwable camera probe | P1 | M | Throwable item + drone camera; recovery and battery; no damage |
| W06 | Motion scanner | P1 | S–M | Sensor readout for nearby moving creatures; reuse senses; no perfect knowledge through all geometry |
| W07 | Portable light tower/beacon | P1 | S | Deployable light and finite battery; existing gadget and lighting model |
| W08 | Portable shield projector | P3 | M–L | Fictional temporary directional barrier; visual readability and cover integration are prerequisites |
| W09 | Rescue harness and stretcher interaction | P2 | M | Existing wounded transport; make two-person extraction a distinct objective |
| W10 | Multi-mode survey tool | P2 | S–M | Scan objects, identify hazards and tag objectives; useful in Devonian Reef and sci-fi maps |

For W01–W04, use game-only abstract balance values, new original visual design and existing effects interfaces. Add weapon/inventory/shop/model anchors and tests where required; preserve 1944 arsenals. W05–W10 should not require adding firearms when an item or gadget is sufficient.

## Shared gameplay improvements

| ID | Proposed slice | Priority | Size | Evidence |
|---|---|---|---|---|
| G01 | Unified driver/gunner/remote view switching | P1 | M | V01/V02 can hand control back without leaving the squad stuck |
| G02 | Vehicle service and finite optional resupply | P1 | M | V10 + B01/B02; consistent inventory and damage handling |
| G03 | Reusable extraction objective | P1 | M | Board a rescued unit, reach marked exit, survive; works on a test map |
| G04 | Context interaction for service points | P1 | S–M | Clear prompt, action, completion, cancellation; share with buildings |
| G05 | Map-editor entries for every verified new entity | P1 | S | Stable serialized names; existing saves still load |
| G06 | Optional vehicle-mounted lights and camera feedback | P2 | M | Prove a night route and performance budget |
| G07 | Mission variants with bounded pools of objectives | P2 | M | Use existing custom goals first; deterministic seed and repeatable validation |

## Validation and order

1. V01/G01 -> V02/W05 -> V03 -> V10/G02. Each is a separately reviewable change.
2. Start with a small deterministic sandbox and the named existing map; record control transitions, status, damage/repair, save/load when applicable and map reset.
3. Compare TOASTER and HIGH on the same route; collect update/render timing, draw calls and entity counts before/after. Report measured results only.
4. Follow repository AGENTS.md for check/build/headless evidence and CI; add tests and documentation per implemented feature. Do not deploy all proposals together.
