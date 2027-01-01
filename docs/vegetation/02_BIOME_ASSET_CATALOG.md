# Vegetation asset catalog by biome

These asset IDs, triangle counts, distances, and dimensions are production proposals. Check the current meshes and gameplay systems before creating variants.

## Asset conventions

Use glTF 2.0, right-handed Y-up, meters, and a pivot at the base. A root skirt from −0.08 to −0.15 m is a candidate for continuity on slopes up to roughly 30 degrees. Name meshes veg_<biome>_<category>_<species>_<variant>_lod<n>.glb. The biome codes are grass (meadow), crop (farmland), temp (temperate forest), jung (jungle), arid (dry steppe), and wet (riverbank and wetland).

For cards, target at most 25% transparent polygon area after trimming and verify actual overdraw. Compare six- to eight-vertex contour hulls with opaque geometry. Use vertex color R for baked AO, G for flutter phase, B for flexibility, and A for thickness or a normalized branch index. If both thickness and branch index are needed, give them separate storage.

Proposed texture payloads are sRGB albedo plus coverage-preserving alpha, linear tangent normals, linear RGB for AO/roughness/metallic with alpha for transmission thickness, and branch pivot data in a suitable linear texture or vertex stream. Bake hemispherical impostor atlases with optional normals and depth. Test 8×8 versus 12×12 directions and validate the runtime transcode target for each texture. Dimensions below are example atlas sizes.

Route A is procedural micro vegetation. Route B is persistent macro vegetation. Fade means transfer the visual cue to terrain or remove it at distance.

## Meadow and grassland

Use irregular clumps, wind waves, and clean borders around paths and forest edges.

| Asset ID | Description | Route | LOD0 / LOD1 triangles | Distant representation | Texture and interaction |
| --- | --- | --- | ---: | --- | --- |
| veg_grass_blade_short | Green/olive short grass | A | 9 / 3 | Terrain fade | Procedural, fast recovery |
| veg_grass_blade_tall | Tall grass, 0.6–1.0 m | A | 9 / 3 | Terrain fade | Procedural, temporary tracks |
| veg_grass_weed_dry | Gold dry clumps | A | 9 / 3 | Terrain fade | Procedural, medium trample |
| veg_grass_flower_wild | Wildflower clusters, three colors | A / instanced | 12 / 4 | Cull beyond 35 m | Shared 512² atlas, interaction field |
| veg_grass_bush_low_a/b | Low shrub, two variants | B | 320 / 110 | Impostor beyond 65 m | 1024² atlas, elastic recovery |
| veg_grass_thistle_a | Sparse prickly clump | B | 140 / 48 | Cull beyond 45 m | 1024² atlas, interaction field |

## Farmland

Keep furrows readable from tactical view and test warm backlighting and visible crop tracks near the player.

| Asset ID | Description | Route | LOD0 / LOD1 triangles | Distant representation | Texture and interaction |
| --- | --- | --- | ---: | --- | --- |
| veg_crop_wheat_mature | Gold wheat, 0.9–1.2 m | A | 9 / 3 | Terrain furrows | Procedural, visible trample tracks |
| veg_crop_wheat_green | Green/yellow young wheat | A | 9 / 3 | Terrain fade | Procedural, slow recovery |
| veg_crop_barley_a | Low barley/oats | A | 7 / 3 | Terrain fade | Procedural, medium trample |
| veg_crop_corn_stalk | Tall corn, 1.8–2.2 m | B opaque | 64 / 24 | Impostor or thin beyond 60 m | 1024² atlas, vehicle breakage |
| veg_crop_sunflower_a | Sun-facing sunflower | B | 96 / 32 | Impostor beyond 55 m | 1024² atlas, interaction field |
| veg_crop_vine_row | Trellised vine row, 2 m module | B | 480 / 180 | Impostor beyond 75 m | 1024² atlas, blocks infantry, crushable |
| veg_crop_hedgerow_a/b | Hedgerow, 4 m module | B | 750 / 260 | Impostor beyond 85 m | 1024² atlas, cover, crushable |

## Temperate forest

Use recognizable canopy silhouettes with coherent branch motion and stronger AO inside the crown.

| Asset ID | Description | LOD0 / LOD1 / LOD2 triangles | Distant representation | Texture and interaction |
| --- | --- | ---: | --- | --- |
| veg_temp_tree_oak_a/b/c | Adult oak, 10–15 m | 3800 / 1400 / 450 | Impostor beyond 95 m | 1024² bark, 2048² leaves, trunk collider, 6–10 pivots |
| veg_temp_tree_pine_a/b/c | Conifer, 12–20 m | 3200 / 1100 / 380 | Impostor beyond 105 m | 1024² bark, 2048² needles, trunk collider and flexible crown |
| veg_temp_tree_birch_a/b | Slender birch, 9–13 m | 2400 / 850 / 280 | Impostor beyond 90 m | 1024² bark and leaves, trunk collider and bend |
| veg_temp_sapling_a/b | Young tree, 2.5–4 m | 650 / 220 / — | Impostor beyond 65 m | Shared forest atlas, vehicle bending |
| veg_temp_fern_a/b | Forest fern, opaque or hull | 90 / 32 / — | Cull beyond 40 m | 1024² understory atlas, elastic |
| veg_temp_bramble_a | Thick brambles | 380 / 130 / — | Impostor beyond 60 m | 1024² understory atlas, infantry slowdown candidate |
| veg_temp_log_moss_a/b | Mossy fallen log, static prop | 420 / 160 / — | Cull beyond 80 m | 1024² bark/moss, low cover, box collider |

## Jungle

Build a wet ground layer, broadleaf understory, and tall canopy. Match visual density when comparing leaf representations.

| Asset ID | Description | LOD0 / LOD1 / LOD2 triangles | Distant representation | Texture and interaction |
| --- | --- | ---: | --- | --- |
| veg_jung_tree_kapok_a/b | Canopy emergent with buttress roots, 18–26 m | 5200 / 1900 / 620 | Impostor beyond 110 m | 2048² bark and canopy, trunk/root blockers, pivots |
| veg_jung_palm_coconut_a/b | Curved tall palm, 10–16 m | 2200 / 820 / 260 | Impostor beyond 95 m | 1024² trunk and 2048² foliage, opaque pivoted fronds |
| veg_jung_banana_a/b | Banana or plantain, 3–5 m | 680 / 240 / — | Impostor beyond 70 m | 2048² tropical atlas, broad opaque leaves, strong field response |
| veg_jung_fern_giant_a/b | Giant fern, 1.5–2.5 m | 220 / 78 / — | Impostor beyond 55 m | 2048² understory atlas, hull or opaque, quick recovery |
| veg_jung_broadleaf_a/b/c | Monstera, alocasia, philodendron | 120 / 44 / — | Cull beyond 45 m | 2048² understory atlas, opaque, roughness around 0.28 |
| veg_jung_bamboo_cluster | Bamboo stand, 6–9 m | 1100 / 380 / 140 | Impostor beyond 85 m | 1024² bamboo atlas, group collider and synchronized sway |
| veg_jung_vine_hang_a/b | Hanging canopy vines | 160 / 56 / — | Cull beyond 50 m | Shared tropical atlas, pendular movement |

## Dry steppe

Use sparse planting, strong silhouettes, and ochre or gray foliage.

| Asset ID | Description | LOD0 / LOD1 / LOD2 triangles | Distant representation | Texture and interaction |
| --- | --- | ---: | --- | --- |
| veg_arid_grass_tuft | Procedural dry grass clump | 7 / 3 / — | Terrain fade | Interaction field |
| veg_arid_scrub_a/b | Thorny scrub | 280 / 95 / — | Impostor beyond 60 m | 1024² dry atlas, stiff response |
| veg_arid_cactus_a/b | Columnar cactus or prickly pear, opaque | 340 / 110 / — | Impostor beyond 75 m | 1024² dry atlas, breakable, no wind |
| veg_arid_tree_acacia_a/b | Flat-top acacia, 6–10 m | 2600 / 920 / 310 | Impostor beyond 95 m | 2048² bark/leaves, trunk collider and pivots |
| veg_arid_tree_dead_a/b | Leafless tree, opaque | 950 / 340 / 120 | Impostor beyond 85 m | 1024² bark, trunk collider |

## Riverbank and wetland

Blend water and land naturally. Use reeds, aquatic motion, and willow silhouettes.

| Asset ID | Description | LOD0 / LOD1 / LOD2 triangles | Distant representation | Texture and interaction |
| --- | --- | ---: | --- | --- |
| veg_wet_reed_tall | Procedural cattails and reeds, 1.2–2.0 m | 9 / 3 / — | Terrain fade | Elastic interaction field |
| veg_wet_lilypad_a/b | Opaque floating lily pad | 32 / 12 / — | Cull beyond 45 m | 1024² riverbank atlas, follows waves and local disturbance |
| veg_wet_tree_willow_a/b | Weeping willow, 10–14 m | 3900 / 1450 / 480 | Impostor beyond 95 m | 1024² bark, 2048² branch atlas, trunk collider and hanging wind motion |
| veg_wet_mangrove_a/b | Mangrove with aerial roots | 3400 / 1250 / 420 | Impostor beyond 90 m | 2048² wetland atlas, blocks vehicles and slows infantry |

## Candidate gameplay metadata

| Family | Cover or concealment | Infantry / vehicle movement penalty | Flammability | States and resource |
| --- | --- | --- | --- | --- |
| Short grass | None | 0% / 0% | Low | Healthy, flattened, scorched |
| Ripe wheat | Conceals crouched infantry | 5% / 0% | Very high | Healthy, tracks, burning, stubble. Food or objective candidate |
| Corn and tall reeds | Conceals standing infantry | 15% / 5% | High | Healthy, broken, burned. Optional resource |
| Brambles and understory | Light cover candidate | 25% / 10% | Medium | Healthy, flattened, destroyed |
| Large trees | Trunks block sight and projectiles | Trunk blocks both. Falling rules may differ | Medium | Healthy, burning, fallen, stump. Wood candidate |

## Asset production order

1. Vertical slice with eight assets: short and tall grass, ripe wheat, oak A, pine A, coconut palm A, giant fern A, and low shrub A.
2. Add tree variants, corn, kapok, tropical broadleaves, dry scrub, acacia, and reeds.
3. Produce hedgerows, vines, bamboo, lianas, willows, mangroves, fallen logs, and burned trees or stumps.
