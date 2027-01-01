# Hollow Station | West Hall visual pilot

The architectural pilot runs from the south entrance toward the generator, between Z 12 and Z 31. The station uses shared fixture rules. New architecture and the service outlets stay in the pilot. Room bounds, doors, floor and ceiling colliders, paths, mission stages and inventory remain defined by the original map.

## Changes

- Separately configured red emergency fixtures and cool service lights. Powered and Open use service lighting, Dark uses emergency lighting plus a watch-room standby fixture, and Escape pulses the red network and cuts most service lights.
- The view room and open adjoining portals determine which fixtures contribute. Advanced presets use local cones and a small service-light bounce. Classic and TOASTER use short point-light fallbacks. The map uses fixed exposure, dark ambient, local emitter halos and the preset's screen-space contact occlusion. The engine uses the existing directional shadow maps and has no per-fixture shadow map through the current spotlight API.
- Real layered bulkheads, recessed panels and glazing, captive utility rails, a service plenum, pressure pipes with flange joints, electrical cables, louvers, and a grated floor with a recessed bed. The generator door and ventilation exits remain in their original locations.
- Existing paint, gunmetal, anodized and molded PBR maps supply different normal and roughness responses. The pilot adds vertex-baked edge and rust variation, local condensate films, and two modeled steam outlets. One service spotlight enables local froxel scattering in advanced presets.

## Fixed camera comparisons

Run the [comparison script](../sandbox/hollow_west_comparison.txt) at 1280 ? 720 with an empty maps directory. It writes the fixed 66? views, first-person and over-the-shoulder views, and a performance CSV to `sandbox/out/hollow_west/`.

The original, lighting, architecture, and final captures from the pilot were stored locally in `target/hollow-overhaul/`. The measurements below describe those historical captures.

## Lighting audit and frame measurements

The archived stock build was used for the source ablations. Mean displayed luminance in a fixed corridor crop on a 0–255 scale was 118.84 with the stock sources, 95.21 with the flashlight off, and 80.43 with the flashlight and local probes off. Switching off LTC while leaving the probes on changed this value to 121.53 with the flashlight off. That switch also raises the original point-light gain, so this measures the engine's combined change in distribution. The old camera light was a 4.2 m, intensity 0.50 fill applied over the shoulder. The early passes exposed an engine post-process interaction: film halation sampled a fallback texture when the bloom graph was disabled. Film halation is now disabled for Hollow Station, leaving the local red spotlights and emitter halos as the red sources.

One sample per pass on Intel UHD 620 with Vulkan, HIGH, 1280 × 720, headless, fixed WEST HALL Powered view. Frame and GPU figures are recorded observations from individual runs. Legacy fixture counts are reconstructed from the original room and lamp layout. Final counts are station submissions before renderer culling and exclude player gear or effects.

| Version | Mean frame | GPU sample | Draw calls | Point / spot / LTC submissions |
| --- | ---: | ---: | ---: | --- |
| Original | 77.077 ms | 74.02 ms | 80 | 14 point and 14 LTC ceiling sources, plus beacon and gear lighting |
| Lighting | 37.442 ms | 35.10 ms | 78 | 13 / 7 / 0 |
| Architecture | 41.840 ms | 38.60 ms | 78 | 13 / 7 / 0 |
| Final | 52.696 ms | 49.65 ms | 78 | 7 / 13 / 0 |

The original pilot passed the Hollow Station and mesh budget checks with seed 0. The mission and collision tests remain available in `src/game/hollow.rs` and `src/game/world/hollow.rs`.

The shared reference link exposed its text preview. The linked artwork could not be accessed in the session.
