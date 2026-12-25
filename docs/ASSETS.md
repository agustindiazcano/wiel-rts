# Assets: what is missing and how to build it

Inventory of the 3D models that the game lacks, those that need a second version, and the plan to make them with more detail. Written on 2026-12-25 against `main` at `f0afb26` and Wiel Engine v0.1.5.

How it was measured: triangles come from `cargo test --profile iter lod_table -- --nocapture`. Shapes were checked on captures of the editor's palette, BIG CITY and TOWN made with `--headless` in PHOTOREAL. No frame times were taken.

## Done so far
Phases 0 to 2 and 4, on 2026-12-25. The tables below keep the state before them.
- **0, base**: `models/catalog.rs` holds the size, budget and builder of each new model, and the pages of the editor come from it. `sandbox/assets_tour.txt` captures them. The starting figures of the benchmarks are missing: they need the real GPU.
- **1, interiors**: 33 pieces of furniture and goods in `models/furniture.rs`, placed in BIG CITY and TOWN. Still made of boxes: the front desks of the police and the hospital, the bunks of the cells, the operating table, the gun rack and the counter of the burger joint. Fine wood waits for a material in the engine; meanwhile each board has its own plain shade.
- **2, food**: can, water, bread, apple and bananas in `models/food.rs`, as things on tables and as inventory items, plus the field ration and the bandage. The rest of the food of the list is missing.
- **Triangles per frame**, PHOTOREAL at 1280x640, before and after: shop of BIG CITY 590,000 and 761,000; flat 631,000 and 670,000; office 582,000 and 686,000; market of TOWN 188,000 and 563,000; hospital 124,000 and 146,000. The market is the first thing to measure on the UHD 620.
- **4, vehicles**: 20 vehicles and two tanks are drawn as a body plus wheels that roll and steer (`models/chassis.rs`), in PHOTOREAL and near the camera; TOASTER and the distance keep the model in one piece. New bodies for the sedan, taxi, police car, bus, ambulance and fire engine (`models/fleet.rs`, 3,900 to 8,800 triangles), and a battle tank with its turret and its wreck (`models/tank.rs`, 12,000 and 8,800). Hatchback, SUV and van (`models/family.rs`, 2,000 to 2,100 triangles the simple ones and 4,000 to 4,300 the detailed ones) and a medium tank of 1944 (`models/sherman.rs`, 11,700). The tracks of both tanks move and their guns go up and down. Missing, with priority 2: the infantry fighting vehicle, the light car and the half-track of 1944, and the 88 mm gun.
- **Triangles per frame of phase 4**, at 1280x640, before and after, on one view of each map: PHOTOREAL, BIG CITY 476,000 and 531,000, WALL STREET 777,000 and 818,000, BLACKSTORM 251,000 and 268,000. In TOASTER the three are the same as before. With the hatchback, the SUV and the van, the view of BIG CITY goes from 203,000 to 202,000 triangles and from 77 to 86 draw calls in TOASTER, and from 531,000 to 569,000 and from 126 to 142 in PHOTOREAL; the other two maps do not change.

## Where the game stands
- `MeshId` has 364 meshes with 1.33 million triangles at full detail. The lists after it (BIG CITY, TOWN and ground tiles) add 230 meshes and 1.59 million, almost all of them ground.
- This list has 177 rows: 127 new and 50 to redo. 58 of them have priority 1. Some rows hold several variants.
- The detail is uneven. The officer's carbine has 20,838 triangles; the older rifle, 4,204; the sedan, 396; the fern, 44.

| Area | Finding | Evidence |
|---|---|---|
| Interiors | The weakest area. Furniture is made of plain boxes. A desk is a solid block that shows floor planks, because `MAT_WOOD` has one plank pattern for everything | `rooms.rs::desk`, `bed`, `furnish`; `town.rs::table`, `sofa` |
| Food | None. Goods on shelves are colored boxes, fruit is green cubes and the ration on the ground is `MeshId::Box` scaled | `town.rs::market`, `loot.rs` |
| Vegetation | Six plants for the temperate and jungle maps. `JungleTree`, `Palm`, `Fern`, `StreetTree`, `Sagebrush`, `Yucca` and `Frond` have no automatic levels of detail (`MeshKind::Full`); only `StreetTree` has distant versions, on BIG CITY | `models.rs::traits` |
| Ground cover | One grass patch for every biome. No flowers, reeds, leaf litter, roots, logs or stones by size | `props.rs::grass_patch` |
| Vehicles | The first generation has 396 to 786 triangles, against 2,300 to 3,600 for the cars and trucks of WALL STREET. Wheels are part of the body, so they neither spin nor steer | `city.rs`, `traffic.rs::wheel` |
| Wildlife | Dinosaurs, squid and alien fauna. No ordinary animal, and `anim_beast.wgsl` has no gait for a four-legged mammal (the only four-legged run belongs to one xenomorph) | `anim_beast.wgsl`, `anim_xeno.wgsl` |
| Weapons | 26 usable weapons, but no attachments. Four have a detailed model for PHOTOREAL (`firearms.rs`), besides the carbine of the officer | `loot.rs`, `items.rs` |

## Biomes
The maps made in the editor offer 16 grounds, but most have no objects of their own.

| Biome | Ground today | Objects today | Missing |
|---|---|---|---|
| Temperate forest | Yes | Pine, dead tree, rock, grass | Broadleaf trees, undergrowth, logs, stumps, flowers |
| Farmland | Dirt, dry grass | Ruined walls, fence | Crops, hay, barn, silo, tractor, livestock |
| Wetland | Mud | None | Reeds, lily pads, mangrove, willow, dock |
| Jungle | Yes | Tree, palm, fern, temple | Bamboo, banana plant, vines, large-leaf plants, second canopy tree |
| Desert | Yes | Mesa, butte, arch, boulder, saguaro, sagebrush, yucca | Barrel cactus, prickly pear, tumbleweed, dry bones, oasis palm |
| Savanna | Dry grass | None | Acacia, baobab, tall grass, termite mound |
| Coast | Sand | Palm, islet | Driftwood, shells, coral, kelp, sea stack, tide rocks |
| Alpine | Rock, snow | None | Scree, cliff modules, dwarf pine, snow-covered pine |
| Tundra and ice | Snow, ice | Ice block, station modules | Icicles, pressure ridge, snowdrift, ice cave, lichen rock |
| Volcanic | Ash, lava | None | Basalt columns, vent, lava crust, charred trunk |
| Caves | None | Alien hive only | Stalactite, stalagmite, column, cave wall modules |
| Alien | Yes | Cap tree, frond, crystal, spore pod, hive pieces | Covered for now |

## Missing models
- **State**: `New`, or `Redo` with the triangles it has today.
- **Size**: real width x height x depth in meters, the target for the model and its collider.
- **Tris**: proposed budget at full detail. The budgets are design limits, not measured costs.
- **Way**: `R` Rust builder, `S` SDF generator in `tools/models`. See [Which way to build each one](#which-way-to-build-each-one).
- **P**: 1 first, 3 last.

### Nature: trees and plants
| Model | State | Size | Tris | Way | P |
|---|---|---|---|---|---|
| Oak, 2 variants | New | 9 x 11 x 9 | 5,000 | R | 1 |
| Birch | New | 4 x 12 x 4 | 3,500 | R | 1 |
| Bush, 2 variants | New | 1.6 x 1.3 x 1.6 | 900 | R | 1 |
| Fern | Redo, 44 | 1.2 x 0.7 x 1.2 | 400 | R | 1 |
| Tall grass | New | 1.0 x 0.9 x 1.0 | 400 | R | 1 |
| Jungle tree | Redo, 784 | 10 x 14 x 10 | 5,000 | R | 1 |
| Palm | Redo, 324 | 5 x 8 x 5 | 2,500 | R | 1 |
| Fallen log | New | 5 x 0.7 x 0.7 | 1,500 | S | 1 |
| Stump with roots | New | 1.2 x 0.6 x 1.2 | 1,200 | S | 2 |
| Wildflowers, 3 colors | New | 0.6 x 0.4 x 0.6 | 300 | R | 2 |
| Reeds | New | 0.8 x 1.8 x 0.8 | 350 | R | 2 |
| Lily pads | New | 1.5 x 0.1 x 1.5 | 250 | R | 3 |
| Willow | New | 9 x 9 x 9 | 5,000 | R | 3 |
| Mangrove | New | 6 x 7 x 6 | 4,500 | R | 3 |
| Bamboo clump | New | 2 x 8 x 2 | 2,000 | R | 2 |
| Banana plant | New | 3 x 4 x 3 | 1,200 | R | 2 |
| Hanging vines | New | 2 x 4 x 0.3 | 500 | R | 2 |
| Acacia | New | 10 x 7 x 10 | 4,500 | R | 2 |
| Baobab | New | 12 x 15 x 12 | 5,000 | S + R | 3 |
| Prickly pear | New | 1.2 x 1.2 x 1.0 | 900 | S | 2 |
| Barrel cactus | New | 0.6 x 0.8 x 0.6 | 900 | R | 3 |
| Tumbleweed | New | 0.8 x 0.7 x 0.8 | 500 | R | 3 |
| Snow-covered pine | New | 4 x 8 x 4 | 4,000 | R | 2 |
| Charred trunk | New | 0.8 x 5 x 0.8 | 1,000 | S | 3 |
| Wheat and corn rows | New | 3 x 2.2 x 1 | 700 | R | 2 |
| Mushrooms | New | 0.3 x 0.2 x 0.3 | 300 | S | 3 |

### Nature: ground and rock
| Model | State | Size | Tris | Way | P |
|---|---|---|---|---|---|
| Rock set: pebble, stone, boulder | Redo, one of 1,498 | 0.2, 0.8 and 2.5 | 200, 900, 2,500 | S | 1 |
| Cliff modules, 3 | New | 8 x 6 x 3 | 4,000 | S | 1 |
| Scree patch | New | 4 x 0.4 x 4 | 1,500 | S | 2 |
| Dirt mound and shell crater rim | New | 4 x 0.8 x 4 | 1,200 | S | 2 |
| Leaf litter and twigs | New | 1.5 x 0.1 x 1.5 | 300 | R | 2 |
| Exposed roots | New | 2.5 x 0.4 x 2.5 | 1,200 | S | 3 |
| Basalt columns | New | 4 x 5 x 3 | 2,000 | R | 2 |
| Volcanic vent and lava crust | New | 3 x 1 x 3 | 1,800 | S | 3 |
| Stalactite, stalagmite, column | New | 1 x 3 x 1 | 1,200 | S | 2 |
| Cave wall modules, 3 | New | 6 x 4 x 2 | 3,500 | S | 3 |
| Ice block | Redo, 105 | 3 x 5 x 2.6 | 1,800 | S | 2 |
| Icicles and snowdrift | New | 3 x 1 x 1 | 900 | S | 2 |
| Pressure ridge | New | 8 x 2 x 3 | 2,500 | S | 3 |
| Driftwood | New | 2.5 x 0.4 x 0.6 | 900 | S | 3 |
| Coral and kelp | New | 1.2 x 1.5 x 1.2 | 1,200 | S + R | 3 |
| Termite mound | New | 1.5 x 2.5 x 1.5 | 900 | S | 3 |
| Bones: skull and ribs | New | 1.5 x 0.8 x 1 | 1,800 | S | 3 |

### Wildlife
All of these except birds and fish need the four-legged gait first (see [Preparation](#preparation)).

| Model | State | Size | Tris | Way | P |
|---|---|---|---|---|---|
| Deer | New | 0.5 x 1.5 x 1.8 | 4,000 | S | 2 |
| Dog | New | 0.3 x 0.65 x 1.0 | 3,500 | S | 2 |
| Wolf, sharing the dog's rig | New | 0.4 x 0.8 x 1.4 | 3,500 | S | 2 |
| Bear | New | 1.0 x 1.2 x 2.0 | 4,500 | S | 3 |
| Cow | New | 0.8 x 1.45 x 2.4 | 4,000 | S | 3 |
| Horse | New | 0.6 x 1.6 x 2.4 | 4,500 | S | 3 |
| Bird for flocks: gull and crow | New | 1.0 span | 300 | R | 2 |
| Fish for schools | New | 0.4 long | 250 | R | 3 |

### Interiors: homes
| Model | State | Size | Tris | Way | P |
|---|---|---|---|---|---|
| Sofa | Redo, boxes | 2.0 x 0.85 x 0.9 | 1,800 | S | 1 |
| Armchair | New | 0.9 x 0.9 x 0.9 | 1,400 | S | 2 |
| Double and single bed | Redo, boxes | 1.5 x 0.95 x 2.05 | 1,800 | S | 1 |
| Dining table | Redo, boxes | 1.4 x 0.75 x 0.9 | 600 | R | 1 |
| Wooden chair | Redo, boxes | 0.45 x 0.9 x 0.5 | 700 | R | 1 |
| Wardrobe | Redo, box | 1.0 x 2.0 x 0.6 | 700 | R | 1 |
| Chest of drawers and nightstand | Redo, box | 0.9 x 0.8 x 0.45 | 600 | R | 2 |
| Bookcase with books | Redo, boxes | 1.0 x 1.9 x 0.32 | 1,500 | R | 1 |
| Television and its stand | Redo, boxes | 1.2 x 1.1 x 0.4 | 500 | R | 2 |
| Kitchen counter with sink | Redo, box | 1.2 x 0.92 x 0.62 | 1,400 | R | 1 |
| Wall cabinets | New | 1.2 x 0.7 x 0.35 | 500 | R | 2 |
| Stove with oven | New | 0.6 x 0.9 x 0.62 | 1,300 | R | 1 |
| Refrigerator, shut and open | Redo, box | 0.7 x 1.85 x 0.7 | 1,200 | R | 1 |
| Toilet | New | 0.38 x 0.78 x 0.68 | 1,500 | S | 1 |
| Washbasin with mirror | New | 0.55 x 1.8 x 0.45 | 1,100 | S | 2 |
| Bathtub and shower | New | 0.75 x 0.58 x 1.7 | 1,300 | S | 2 |
| Washing machine | New | 0.6 x 0.85 x 0.6 | 900 | R | 3 |
| Rug, curtains, picture frames | Redo, boxes | 2.0 x 1.4 | 400 | R | 3 |
| Floor, table and ceiling lamps | Redo, box | 0.4 x 1.6 x 0.4 | 600 | R | 2 |
| Potted plant | Redo, box | 0.5 x 1.1 x 0.5 | 700 | R | 2 |
| Door leaf with handle | New | 0.9 x 2.1 x 0.05 | 500 | R | 1 |
| Small items: books, vase, clock, toys | New | 0.1 to 0.3 | 300 | R | 3 |

### Interiors: work, shops and public buildings
| Model | State | Size | Tris | Way | P |
|---|---|---|---|---|---|
| Office desk with drawers | Redo, boxes | 1.5 x 0.74 x 0.75 | 900 | R | 1 |
| Swivel chair | Redo, boxes | 0.65 x 1.1 x 0.65 | 1,600 | R | 1 |
| Computer: monitor, keyboard, mouse, tower | Redo, boxes | 0.55 x 0.5 x 0.2 | 900 | R | 1 |
| Filing cabinet | Redo, box | 0.46 x 1.32 x 0.62 | 500 | R | 1 |
| Meeting table and whiteboard | New | 3.0 x 0.75 x 1.2 | 900 | R | 2 |
| Copier, water cooler, paper bin | New | 0.6 x 1.1 x 0.6 | 1,000 | R | 2 |
| Cubicle partition | New | 1.5 x 1.4 x 0.05 | 250 | R | 2 |
| Shop shelf, empty, for the goods | Redo, boxes | 1.0 x 1.75 x 0.8 | 500 | R | 1 |
| Drinks fridge with glass door | Redo, boxes | 1.25 x 2.0 x 0.75 | 900 | R | 1 |
| Checkout with till and belt | Redo, boxes | 0.8 x 1.2 x 2.2 | 1,300 | R | 1 |
| Shopping cart and basket | New | 0.6 x 1.0 x 1.0 | 1,600 | R | 2 |
| Fruit stand | Redo, boxes | 0.9 x 0.95 x 1.3 | 600 | R | 1 |
| Vending machine | New | 0.95 x 1.83 x 0.8 | 900 | R | 2 |
| Restaurant booth | Redo, boxes | 1.2 x 1.1 x 1.8 | 900 | R | 2 |
| Commercial kitchen: grill, fryer, hood | Redo, boxes | 1.2 x 0.9 x 0.8 | 1,500 | R | 2 |
| Hospital bed | Redo, boxes | 0.95 x 1.1 x 2.1 | 2,200 | R | 1 |
| Drip stand and monitor | Redo, boxes | 0.5 x 1.9 x 0.5 | 900 | R | 2 |
| Wheelchair and stretcher | New | 0.65 x 0.95 x 1.05 | 1,800 | R | 2 |
| Operating table with lamp | New | 0.6 x 2.2 x 2.0 | 2,200 | R | 3 |
| Cell bars, bunk and lockers | Redo, boxes | 2.0 x 2.3 x 0.1 | 900 | R | 2 |
| Pallet, cardboard boxes, pallet jack | Redo, boxes | 1.2 x 0.15 x 0.8 | 700 | R | 1 |
| Warehouse rack | New | 2.7 x 4.0 x 1.1 | 900 | R | 2 |
| Workbench, toolbox, hand tools | New | 1.8 x 0.9 x 0.7 | 1,800 | R | 2 |
| Fire extinguisher, alarm, exit sign | New | 0.18 x 0.5 x 0.18 | 500 | R | 2 |
| Ducts, pipes, breaker panel, radiator | New | 1 m modules | 400 | R | 2 |
| Classroom desk, church bench, bar counter | New | 0.6 to 3.0 | 700 | R | 3 |

### Food
Small instanced meshes. They dress kitchens, shops and mess tables. Those marked with * would also be items of the inventory.

| Model | State | Size | Tris | Way | P |
|---|---|---|---|---|---|
| Can*, 1 mesh and several tints | New | 0.075 x 0.11 | 200 | R | 1 |
| Water bottle* | New | 0.065 x 0.22 | 300 | R | 1 |
| Glass bottle | New | 0.075 x 0.30 | 300 | R | 1 |
| Cereal box and milk carton | New | 0.19 x 0.30 x 0.07 | 80 | R | 1 |
| Bread loaf* | New | 0.12 x 0.11 x 0.25 | 400 | S | 1 |
| Apple*, orange and lemon | Redo, cubes | 0.08 | 250 | S | 1 |
| Banana bunch* | New | 0.20 x 0.08 x 0.12 | 500 | S | 1 |
| Watermelon and pumpkin | New | 0.28 | 450 | S | 2 |
| Tomato, potato, carrot, cabbage | New | 0.06 to 0.20 | 300 | S | 2 |
| Meat: steak, ham, sausages | New | 0.20 | 450 | S | 2 |
| Fish on ice | New | 0.35 | 400 | S | 3 |
| Cheese wheel and wedge | New | 0.25 | 250 | R | 2 |
| Egg carton | New | 0.30 x 0.07 x 0.10 | 500 | R | 3 |
| Burger, fries and paper cup | New | 0.11 | 600 | S | 2 |
| Pizza, whole and in its box | New | 0.33 | 600 | S | 3 |
| Field ration* | Redo, a box | 0.21 x 0.05 x 0.13 | 250 | R | 1 |
| Coffee mug, plate, bowl, cutlery | New | 0.08 to 0.27 | 350 | R | 2 |
| Pot, pan, kettle | New | 0.25 | 600 | R | 2 |
| Sacks of flour and rice | New | 0.40 x 0.60 x 0.18 | 500 | S | 2 |
| Crate of vegetables, for the market | New | 0.50 x 0.30 x 0.35 | 1,200 | R + S | 2 |

### Weapons and gear
Dimensions of real weapons follow published lengths; no brand or marking is copied. Weapons stay in Rust and are not exported, as `tools/models/README.md` says.

| Model | State | Size | Tris | Way | P |
|---|---|---|---|---|---|
| Pistol | Done, 4,336 (TOASTER keeps 1,242) | 0.20 long | 8,000 | R | 1 |
| Submachine gun | Done, 11,170 (TOASTER keeps 2,896) | 0.68 long | 12,000 | R | 1 |
| Assault rifle of the marines | Done, 15,954 (TOASTER keeps 4,204) | 0.84 long | 16,000 | R | 1 |
| M249 with belt | Done, 15,100 (TOASTER keeps 3,792) | 1.04 long | 16,000 | R | 1 |
| Shotgun, revolver and sniper rifle | Redo, 1,746 to 3,386 | 0.25 to 1.2 | 12,000 | R | 2 |
| The 13 weapons of 1944 | Redo, 1,074 to 2,672 | Per weapon | 8,000 to 12,000 | R | 2 |
| Magazines by weapon and loose shells | Done: nine models, 224 to 600 | 0.05 to 0.25 | 400; 600 those with several loose pieces | R | 1 |
| Red dot, scope, suppressor, foregrip, bipod | New. Needs a design first: what each one changes and how it is put on | 0.06 to 0.30 | 900 | R | 1 |
| Smoke grenade and stun grenade | Done | 0.06 x 0.14 | 800 | R | 1 |
| Stick grenade of 1944 | New | 0.36 long | 600 | R | 2 |
| Incendiary bottle | New | 0.08 x 0.30 | 500 | R | 2 |
| Demolition charge with timer | New | 0.25 x 0.08 x 0.18 | 900 | R | 2 |
| Marksman rifle | New | 1.00 long | 14,000 | R | 2 |
| Disposable rocket launcher | New | 1.02 long | 5,000 | R | 2 |
| 81 mm mortar with crew position | New | 1.3 long | 3,000 | R | 2 |
| Machete, axe, crowbar, baton | New | 0.5 to 0.9 | 900 | R | 2 |
| Riot shield | New | 0.55 x 0.95 | 900 | R | 3 |
| Weapons of the androids and war frames | New | 0.9 | 5,000 | R | 3 |
| Radio, binoculars, night goggles, gas mask | New | 0.15 to 0.30 | 1,200 | R | 2 |
| Bandage | Redo, a box | 0.10 x 0.05 x 0.07 | 250 | R | 1 |

### Vehicles
| Model | State | Size (W x H x L) | Tris | Way | P |
|---|---|---|---|---|---|
| Wheel set: car, truck, off-road | New, apart from the body | 0.65 to 1.1 | 900 | R | 1 |
| Sedan and taxi | Redo, 396 and 484 | 1.85 x 1.45 x 4.8 | 9,000 | R | 1 |
| Hatchback, SUV and van | New | 1.8 to 2.0 wide | 9,000 | R | 1 |
| Bus | Redo, 658 | 2.55 x 3.1 x 12 | 9,000 | R | 1 |
| Ambulance and fire truck | Redo, 436 and 786 | 2.1 x 2.7 x 6.2 and 2.5 x 3.3 x 9 | 9,000 | R | 1 |
| Pickup and Humvee | Redo, 2,512 and 2,690 | 2.2 x 1.85 x 4.8 | 10,000 | R | 2 |
| Main battle tank, whole | New | 3.7 x 2.4 x 9.8 | 14,000 | R | 1 |
| Tank wreck, from the whole tank | Redo, 488 | 3.7 x 2.4 x 7.9 | 6,000 | R | 1 |
| Infantry fighting vehicle | Redo, 1,516 | 3.2 x 2.9 x 6.5 | 12,000 | R | 2 |
| Medium tank of 1944 | New | 2.6 x 2.7 x 5.9 | 12,000 | R | 1 |
| Light utility car and half-track of 1944 | New | 1.6 x 1.8 x 3.3 and 2.2 x 2.3 x 6.2 | 9,000 | R | 2 |
| 88 mm gun | Redo, 792 | 2.3 x 2.1 x 7.6 | 6,000 | R | 2 |
| Attack helicopter | New | 5.0 x 3.9 x 15 | 12,000 | R | 2 |
| Transport plane, also for the gunship of FORTRESS ISLAND, which has no model | New | 40 x 11.6 x 30 | 9,000 | R | 2 |
| Light airplane | New | 11 x 2.7 x 8.3 | 7,000 | R | 3 |
| Tractor with trailer | New | 2.0 x 2.8 x 4.2 | 8,000 | R | 2 |
| Articulated truck: cab and trailer | New | 2.55 x 4.0 x 16.5 | 10,000 | R | 2 |
| Garbage truck, tow truck, cement mixer | New | 2.5 x 3.5 x 8 | 9,000 | R | 3 |
| Forklift | New | 1.2 x 2.1 x 2.4 | 5,000 | R | 2 |
| Quad bike | New | 1.2 x 1.2 x 2.1 | 5,000 | R | 2 |
| Bicycle | New | 0.6 x 1.05 x 1.75 | 2,500 | R | 2 |
| Snowmobile and tracked snow vehicle | New | 1.2 x 1.3 x 3.0 and 2.5 x 2.6 x 5 | 7,000 | R | 3 |
| Locomotive, freight car, tank car, track | New | 3.0 x 4.6 x 18 | 9,000 | R | 3 |
| Subway or tram car | New | 2.65 x 3.6 x 15 | 8,000 | R | 3 |
| Fishing boat and sailing boat | New | 3.0 x 4 x 9 | 6,000 | R | 3 |
| Bomber of BLACKSTORM | Redo, 242 | 38 x 8 x 29 | 6,000 | R | 3 |
| Destroyer | Redo, 1,044 | 12 x 30 x 114 | 9,000 | R | 3 |

### Outdoors and farm
| Model | State | Size | Tris | Way | P |
|---|---|---|---|---|---|
| Barn | New | 10 x 8 x 14 | 4,000 | R | 2 |
| Silo | New | 5 x 14 x 5 | 1,800 | R | 2 |
| Hay bales, round and square | New | 1.5 x 1.2 | 700 | S | 2 |
| Wooden and stone fences, with gate | New | 3.0 x 1.2 | 600 | R | 1 |
| Power pole and high-voltage tower | New | 0.3 x 10 and 8 x 35 | 600, 2,500 | R | 1 |
| Road signs | New | 0.75 x 2.4 | 250 | R | 1 |
| Playground: swing, slide | New | 3 x 2.5 x 3 | 1,500 | R | 3 |
| Bus stop, mailbox, trash can, parking meter | New | 0.4 to 4.0 | 700 | R | 2 |
| Tent, campfire, sleeping bag | New | 2.2 x 1.4 x 2.6 | 1,200 | S + R | 2 |
| Footbridge, dock and road bridge module | New | 4 to 12 long | 1,800 | R | 2 |
| Air conditioner, antenna, solar panel, roof vent | New | 0.8 to 1.7 | 500 | R | 2 |

## Plan for more detailed models

### Size of the smallest detail worth modelling
Detail is decided by what reaches the screen. The first-person lens of the engine is 70 degrees (`FPS_FOV_DEG`). With 1080 lines there are 540 / tan(35°) = 771 pixels per radian, so a feature of size `s` at distance `d` covers `771 * s / d` pixels. Asking for 3 pixels:

`s_min = 3 * d / 771`

| Use | Distance | Model with geometry from | Leave to the material |
|---|---|---|---|
| Weapon in first person | 0.4 m | 1.6 mm: screws, bevels, serrations | Grain of the polymer |
| Weapon with its sights at 42 degrees | 0.4 m | 0.9 mm: front sight, rear sight, rail | Grain of the polymer |
| Furniture and food | 1.5 m | 6 mm: rounded edges, handles, seams | Weave, wood grain |
| Vehicle on foot | 4 m | 16 mm: panel gaps, mirrors, lamps | Paint wear |
| Tree and rock | 8 m | 31 mm: branches, leaf groups, cracks | Bark, lichen |

If the lens or the target resolution changes, the table is computed again. Triangles for anything smaller cost time and are barely seen. The factor of 3 pixels is a starting point: calibrate it in phase 1 with one piece of furniture built at 1.5, 3 and 6 pixels.

### Which way to build each one
| Way | For | Why |
|---|---|---|
| `R`: `MeshBuilder` in Rust | Furniture, vehicles, weapons, plants | Exact edges and few triangles. `blade` stores how much each leaf bends, so plants sway |
| `S`: SDF in `tools/models` | Rocks, wood, cushions, animals, fruit | Soft joints, folds and erosion. Triangles go where decimation keeps them |
| Models from outside | Not proposed | `Vertex` has no texture coordinates: textures would be lost, and each license would have to be checked |

### Steps for each model
1. **Reference**: note the real dimensions and how it is built (thickness, joints, what holds what). Photographs are only looked at and are listed in `assets/models/REFERENCES.md`.
2. **Test first**: size within 5% of the table, base at y = 0, collider, triangle budget and winding.
3. **Large shapes**: silhouette with the correct proportions. Capture and compare with the reference before adding anything.
4. **Medium shapes**: parts as they are really assembled: legs, drawers, panels, tires, branches.
5. **Small shapes**: bevels, gaps and fastenings, down to `s_min` and no further.
6. **Color**: wear where there is contact, dirt where water stays, occlusion baked by the builder. Color of each material within its real reflectance, as `rock_albedo_is_stone_like` already checks.
7. **Levels**: check in `lod_table` that the last level is small and the outline holds.
8. **Look at it**: captures in TOASTER and PHOTOREAL at the distance of use, 3 times farther and 10 times farther.

### Preparation
Without these, the models above cannot be used or do not look right.

| Change | Where | Needed for |
|---|---|---|
| Catalog: one table with mesh, builder, size, LOD type and palette entry, after `MeshId` like the lists of TOWN. Today each mesh touches `ids.rs`, `models.rs` twice and `palette.rs`, and branches collide on the numbers | Game | Everything |
| Pages of the editor for furniture, food and biomes, with 8 models at most each (`SLOTS`); `TAB` already goes through them | Game | Everything |
| `sandbox/assets_tour.txt`: every new model captured in both modes | Game | Everything |
| Floors that hold models as well as boxes: `rooms.rs::Floor` and `town.rs::Plan`. The collider stays a box, so paths do not change | Game | Interiors, food |
| Wheels as separate instances that spin and steer | Game | Vehicles |
| Four-legged gait in `anim_beast.wgsl` | Game | Wildlife |
| Levels of detail for plants: fewer and larger leaves instead of collapsing edges. `GRASS_LEVELS` already drops blades of grass, without enlarging the rest | Engine | Nature |
| Materials: fine wood without planks, leather, ceramic, rubber, sand, snow, ice. Each layer adds 2.8 MB of textures | Engine | Interiors, biomes, vehicles |
| glTF importer: `bark`, `foliage`, `twill`, `molded`, `anodized` and `glow`, and bending per vertex | Engine | SDF models with bark or leaves |
| Transparent glass. Today only water is blended | Engine | Bottles, fridge doors. Optional: dark opaque glass until then |

### Order
Each row is a series of branches, one per set of models, each with its tests, captures and pull request for the author to approve.

| Phase | Content | Finished when |
|---|---|---|
| 0. Base | Catalog, editor pages, `assets_tour.txt`, starting figures of `bench_interiors.txt`, `bench_town.txt` and `bench_big_maps.txt` | One existing model goes through the catalog with an identical capture |
| 1. Interiors | Floors with models, fine wood in the engine, furniture of priority 1 | No box furniture left in the homes, offices and shops of BIG CITY and TOWN |
| 2. Food | Food of priority 1 on shelves, tables and fridges. New items in the inventory if the author wants them | The market of TOWN has no colored boxes |
| 3. Temperate nature | Levels for plants in the engine; oak, birch, bushes, fern, grass, rocks, logs | The new forest costs no more than the agreed limit on the UHD 620 |
| 4. Vehicles | Separate wheels; sedan, taxi, bus, ambulance, fire truck, tank | They are driven with wheels that turn, and the wreck comes from the whole tank |
| 5. Weapons | Magazines, smoke and stun, and pistol, SMG, rifle and M249 redone: done. Attachments are left | Same anchors and `muzzle_local` as today, checked by a test |
| 6. Biomes | One branch per biome: jungle, desert, ice, savanna, farmland, volcanic, coast, caves | A map made in the editor can be filled with objects of its biome |
| 7. Wildlife | Gait, deer, dog, wolf, birds | They walk without their feet sliding |
| 8. The rest | Priorities 2 and 3 | By decision of the author |

Interiors go first because they have the largest gap and few objects are on screen at once. Vegetation goes after the engine change, because it is repeated many times per frame and today most of it has no levels.

### Performance
- Hard limits: 65,535 vertices per mesh (`u16` indices), 5 levels and 20 bytes per vertex.
- All the meshes are in memory from the start, including those of other maps. The indices of the current ones take about 35 MB without the levels of the terrain. If the new models noticeably delay the start, meshes will have to be loaded per map: measure the start in phase 0.
- Repeated models are drawn by instances, one call per mesh and level. Few different models with tints and scales cost less than many models.
- Every phase measures before and after in the same run with `--release` on the UHD 620, with the PC idle. A phase that lowers the FPS of an existing map by more than 5% goes back to its budgets. The 5% is a proposal for the author to confirm.

### Captures without a graphics card
In a Linux container, `apt-get install mesa-vulkan-drivers` gives a software Vulkan device and `--headless --script` works with it. It serves to look at models, not to measure performance.
