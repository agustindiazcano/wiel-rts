# Vegetation production plan

Use this checklist to decide what to generate, what to adapt, and in what order to add it to Wiel RTS. The [biome catalog](02_BIOME_ASSET_CATALOG.md) owns proposed triangle counts, texture sizes, and LOD distances. The [research plan](04_RESEARCH_PLAN_AND_TEST_MAPS.md) owns performance trials and acceptance targets. A slash groups variants of one family, such as oak A/B/C.

## Wave 1 — Eight assets for the first playable slice

Start with short grass and mature wheat on the same field. Then compare oak and palm against shipped silhouettes, and add the remaining assets to verify density and forest variety. All eight pass the relevant map runs before mass production starts.

| Order | Catalog ID | Production task | First review |
| ---: | --- | --- | --- |
| 1 | veg_grass_blade_short | Generate a procedural short-blade profile and clumps. Use GrassPatch as the existing visual reference. | Wheat and grass map. Equal projected cover, frame p95 and edge stability at 720p in TOASTER/LOW. |
| 2 | veg_crop_wheat_mature | Generate stalk/head profiles and seeded furrows. Add a distant ground pattern for the rows. | Wheat and grass map. Check row readability from above and backlit heads while moving at ground level. |
| 3 | veg_grass_blade_tall | Generate a separate tall profile from the same field generator. | Wheat and grass plus interaction arena. Check silhouette stability, temporary tracks and tactical visibility. |
| 4 | veg_temp_tree_oak_a | Adapt the current Oak. Produce a close branch/leaf variant and preserve the trunk footprint across its LODs. | Wind gallery and mountain route. Check canopy coverage, pivot motion and shadow proxy. |
| 5 | veg_jung_palm_coconut_a | Adapt the current Palm. Prototype opaque, curved fronds with visibly distinct leaflets. | Jungle overdraw map. Compare against the current low mesh during a close walk and canopy orbit. |
| 6 | veg_jung_fern_giant_a | Adapt Fern or generate a larger frond variant. Compare trimmed and opaque silhouettes. | Jungle overdraw map. Match coverage before measuring raster cost. |
| 7 | veg_temp_tree_pine_a | Adapt the conifer generator. Produce a tiered crown and a low-cost distant silhouette. | Wind gallery and mountain route. Check needles in motion and distant silhouette continuity. |
| 8 | veg_grass_bush_low_a | Adapt Bush. Produce a low, irregular silhouette to test shrub density near paths. | Wheat and grass plus RTS stress. Check exclusion margins and visibility from command view. |

## Wave 2 — Biome identity and variation

| Biome | Generate or adapt |
| --- | --- |
| Grassland | Low bush B, dry weed clumps, and a first wildflower mix. |
| Farmland | Young green wheat, barley, and tall corn. Reuse the existing corn rows as a visual and gameplay reference for the corn asset. |
| Temperate forest | Oak B/C, pine B/C, and birch A/B. Use the existing Birch as the base for the new birch pair. Change crown structure across variants so they read at RTS distance. |
| Jungle | Kapok A/B, coconut palm B, giant fern B, banana A/B, and broadleaf A/B. Use JungleTree as the baseline for kapok. Build the HIGH/ULTRA scene with ground cover, understory and canopy. |
| Dry steppe | Dry grass tufts, thorny scrub A/B, and flat-top acacia A/B. |
| Wetland | Tall reeds and floating lily pads A/B. Use the current Reeds as the shoreline reference. |

## Wave 3 — Additional species, props and states

| Biome | Generate or adapt |
| --- | --- |
| Grassland | Thistle A and additional wildflower color mixes within the same family. |
| Farmland | Sunflower A, modular vine rows, and hedgerows A/B. |
| Temperate forest | Sapling A/B, forest fern A/B, bramble A, and mossy log A/B. Compare the existing Log before generating new meshes. |
| Jungle | Broadleaf C, bamboo clusters, and hanging vines A/B. |
| Dry steppe | Cactus A/B and leafless tree A/B. |
| Wetland | Willow A/B and mangrove A/B. Adapt the existing Willow for the first variant. |
| Shared states | Flattened grass or crop tracks, broken corn, burned/stubble crop states, and standing burned, fallen and stump tree states. Reuse existing Stump and fallen-tree behavior where they fit. |

## Generation and integration checklist

- [ ] Record each asset's catalog ID, generator or source file, deterministic seed when used, and references. For authored meshes, follow the catalog's scale, pivot and naming rules.
- [ ] Produce the minimum viable TOASTER/LOW representation first. Compare the result against the shipped asset where one exists. Give distant ground cover a readable terrain pattern or silhouette at tactical height.
- [ ] Produce HIGH/ULTRA detail where close views justify it. Prioritize branching or leaf shape, coherent wind and lighting at player height. Add normal/depth impostor layers or shadow proxies when the paired trials justify them.
- [ ] For each family, verify ground anchoring, stable seed across zoom and reload, and consistent world placement and gameplay bounds across presets. Check road, building and shoreline exclusions where applicable. Add editor palette or brush registration in the integration change that owns it.
- [ ] Review fixed-camera before/after captures and a moving clip at ground and tactical height. Record mesh/instance counts, measured frame p95, and resident memory for the matched scene. Use the research plan for device profiles, frame budgets and test maps.

Existing game references include [short grass and conifers](../../src/game/models/props.rs), [oak, birch, willow, bushes, reeds and wood props](../../src/game/models/plants.rs), [jungle tree, palm and fern](../../src/game/models/jungle.rs), [detailed tree and palm LODs](../../src/game/models/foliage.rs), and [corn rows](../../src/game/models/amoeba_ground.rs).
