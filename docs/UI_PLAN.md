# Field interface plan (2026-12-29)

## Research and constraints

- [Game UI Discoveries](https://www.gamedeveloper.com/design/game-ui-discoveries-what-players-want) discusses how Dead Space uses the avatar and why camera perspective matters. Put live feedback near its physical source when visible. Keep critical information readable in first person and command view.
- [SkyUI Inventory Filters](https://www.nexusmods.com/skyrimspecialedition/mods/205669) narrows a category in one click. Highlight matches without moving items in a spatial backpack.
- [FallUI Item Sorter](https://www.nexusmods.com/fallout4/mods/49656) pairs distinct icons with descriptive names. Show identity, quantities and weight together. Borrow interaction principles only.
- [Xbox contrast guidance](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-102-contrast) calls for contrast against changing backgrounds. Use dark backing, bright type and a second cue alongside color.

## Implementation sequence

1. Branch from the current checkout. Two agents own inventory and menus respectively. The integrator owns shared controls, combat feedback, comparisons and verification. Preserve local work, input bindings, game rules and the engine pin.
2. Prioritize inventory. Keep both 10 by 7 grids, direct manipulation and keyboard actions. Add fast identification, category focus, load feedback and clear actions. Carry the same graphite, mint and amber instrument styling into menus, settings, shop, editor and HUD.
3. Prototype three original gameplay displays with the same telemetry. Compare a suit projection anchored to the soldier, a wrist instrument grouping readouts in one corner and a tactical display with distributed edge readouts. Test in the game with the same scene, checking occlusion, readability, aiming space and camera fallback. Keep a way to compare them.
4. Build and test inventory interactions, layout and navigation. Inspect headless captures of each design, inventory, menus and other screens at multiple sizes. Record evidence, limitations and the default choice. Leave publication to the owner.

## Comparison and decision

The sandbox tour holds the Earth camera and loadout fixed for three screenshots. These are observations from captures, not timed player studies.

| F8 display | Where to look | Trade-off |
| --- | --- | --- |
| Tactical (default) | Vitals at top left, weapon at lower left | Leaves the soldier and surrounding ground clear. Requires looking in two places. |
| Suit | The weapon display follows the projected torso | Shorter distance to the soldier, but it can cover terrain or a nearby unit. Falls back to Tactical placement in first person, command view and unsafe positions. |
| Wrist | All status data at top left | One place to scan, with a taller panel and a longer glance away from the soldier. |

Suit uses camera projection and Wrist uses a grouped screen overlay. Neither requires a new rig or a physical device mesh. The display choice lasts for the session. Shared panels and controls also reach specialist screens, but map-specific overlays still have their own layouts.

For repeatable checks, run the game with `--headless --script sandbox/field_tour.txt --exit-after-script --maps EMPTY_FOLDER` at `--size 1280x720` and `--size 960x720`. Preserve each run's `sandbox/out/field_*.png` before repeating it. Check the two bag counts, category focus, the projected magazine and its fallbacks, and the filtered map list. The test load includes a heavy fuel can. Taking the additional supplies crosses the running threshold, so the shop should flag the load.
