# Optional HD Texture Pack — Analysis, Inventory & Implementation Plan

> **Branch**: `feat/optional-textures` (worktree `../wiel-rts-textures`)
> **Goal**: Add an optional, toggleable HD texture pack for maps, vehicles, buildings, weapons, props, interiors and creatures — **OFF by default** so the game continues to ship and boot with the lightweight procedural textures (`PROCEDURAL` / "ugly default" mode) and zero extra startup cost until enabled.

---

## 1. How Wiel Engine & Wiel RTS Render Textures Today

Understanding the current pipeline determines what textures can be added with zero geometry rework versus what needs new UVs or engine changes:

1. **Static meshes, terrain, buildings, vehicles, weapons, props, and creatures** all share the compact **20-byte `Vertex`** (`wiel-engine/src/types.rs`):
   - `position: [f32; 3]`
   - `normal: [i8; 4]` (`xyz` + `part_id`)
   - `color: [u8; 4]` (`rgb` linear vertex color + `a = material_id`)
   - They have **no explicit UV coordinates**. Instead, `common.wgsl::surface_uv()` computes **object-space box-projected UVs** scaled by `material_params(mat_id).x` (tiles per meter).
2. **Material Texture Arrays** (`wiel-engine/src/textures.rs`):
   - Two `512x512` `Rgba8Unorm` `D2Array` textures with 10 mip levels and `MAT_COUNT = 19` layers:
     - `mat_albedo_rough`: `rgb` = albedo modulation centered at `0.5` (`final_albedo = vertex_color * instance_tint * tex.rgb * 2.0`), `a` = roughness.
     - `mat_normal_height`: `rg` = tangent-space normal XY (`* 0.5 + 0.5`), `b` = cavity AO, `a` = height (used for Parallax Occlusion Mapping in `PHOTOREAL`).
   - Currently, all 19 layers are **procedurally synthesized in Rust at startup**.
   - Both `TOASTER` (1 fetch: `mat_albedo_rough`) and `PHOTOREAL` (both arrays + POM) sample these arrays.
3. **Skinned Characters** (`wiel-engine/src/characters.rs`):
   - The 5 Rocketbox `.chr`/`.tex` characters (`officer`, `marine`, `scientist_m`, `scientist_f`, `worker`) are the only meshes with explicit UVs and BC1/BC3 textures (2048px color, 1024px normal/roughness). They already have a `models textured|procedural` switch.

### Crucial Design Constraint: Neutral Albedo Modulation
Because vertex colors carry the hue of each model (e.g., red fire truck, yellow taxi, and olive tank all use `MAT_PAINT`; green grass, desert sand, and dark mud all use `MAT_TERRAIN`), **material-array textures must encode detail/luminance modulation centered around `0.5` (`128/255`)** rather than baked absolute colors. That way a single HD `MAT_PAINT` or `MAT_CONCRETE` texture upgrades every vehicle and building while preserving each map's and unit's palette.

---

## 2. Texture Sourcing Analysis: Nano Banana Pro vs. Internet (CC0)

Both sources are available and work best as a **hybrid pipeline**:

### A. Internet CC0 PBR Libraries (Poly Haven & ambientCG) — Verified Accessible
- **Verified**: `https://api.polyhaven.com/` responds live (`HTTP 200`) and both **Poly Haven** and **ambientCG** publish **CC0 (Public Domain)** seamless PBR texture sets via public JSON APIs with no attribution or license restrictions.
- **What they provide**: Photogrammetry-scanned, physically calibrated, guaranteed-seamless **Diffuse/Albedo + Normal + Roughness + Displacement/Height + AO** maps at 1K/2K (easily downscaled to 512x512 or 1024x1024).
- **Best for**: Real-world materials where physically accurate normal, roughness, and height maps matter most — asphalt, concrete, brick/masonry, soil/mud/sand, bark, rock/basalt, wood planks, fine furniture wood, fabric/twill, rusted metal, painted sheet metal, rubber, cardboard, snow/ice.

### B. Nano Banana Pro (`image-generator`) — Available Locally
- **What it provides**: On-demand generation of custom, stylized, sci-fi, alien, military, or bespoke textures from text briefs (seamless top-down diffuse textures, decals, billboards, signage, alien surfaces).
- **Important limitation**: Image generators output RGB images (not calibrated tangent-space normal/roughness/height maps). For PBR use in `PHOTOREAL`, generated textures need a post-processing pass in Python (`tools/textures/`) to:
  1. Ensure seamless tiling (edge blending / offset check).
  2. Normalize albedo around `0.5` neutral modulation.
  3. Derive height, Sobel tangent-space normals, cavity AO, and roughness maps (similar to `wiel-engine/src/textures.rs::build_layer`).
- **Best for**: Materials that do **not** exist in real-world photogrammetry libraries — xenomorph biomechanical resin (`MAT_RESIN`), wet insect chitin (`MAT_CHITIN`), alien hive/chimera flesh, military ripstop camo (`MAT_CAMO`), sci-fi gunmetal/anodized/molded polymer patterns, and custom in-world signage/billboards for `NEON SQUARE`, `WALL STREET`, `BIG CITY`, and `TOWN`.

### Recommended Hybrid Strategy
| Source | Target Materials | Why |
|---|---|---|
| **Poly Haven / ambientCG (CC0)** | Concrete, asphalt, brick/stone, soil/terrain, sand, rock/basalt, wood planks, fine wood, bark, foliage, cloth/twill, painted metal, rust, rubber, snow/ice, cardboard | Real scanned normal + height (for POM) + roughness + AO; 100% seamless and CC0 |
| **Nano Banana Pro** | Alien resin, xenomorph chitin, chimera/infected organic flesh, military camo ripstop, sci-fi hull plating, weapon polymer/anodized micro-grain, billboards & shop signs | Impossible to photograph; high artistic control for sci-fi & military themes |

---

## 3. Complete Texture Inventory

### Phase 1 — Direct Replacement of Existing 18 Surface Layers (`MAT_COUNT = 19`, excluding `MAT_RIPPLE`)
Zero changes to any mesh in `wiel-rts`; every map, vehicle, building, weapon, and creature benefits immediately.

| Layer | Constant | Usage in `models/` | Where Seen | Best Source |
|---:|---|---:|---|---|
| 0 | `MAT_TERRAIN` | 18 | Earth, LV-2, Jungle, Desert, Normandy, Chimera, Custom grounds | Poly Haven CC0 (loam/dirt/grass detail) |
| 1 | `MAT_STONE` | 35 | Ruins, Wall Street masonry, Fortress, Town brick, Temple | Poly Haven CC0 (weathered brick / cut stone) |
| 2 | `MAT_WOOD` | 44 | Crates, fences, barricades, cabins, watchtower, furniture | Poly Haven CC0 (rough timber planks) |
| 3 | `MAT_CLOTH` | 74 | Sandbags, tents, uniforms, bags, sofas, beds, curtains | Poly Haven CC0 (coarse woven burlap/canvas) |
| 4 | `MAT_PLAIN` | 345 | Tires, plastic, glass, snow, ice, food, billboards, props | Poly Haven CC0 (subtle matte micro-grain) |
| 5 | `MAT_PAINT` | 293 | Cars, taxis, buses, trucks, tanks, aircraft, barrels, lamps | Poly Haven CC0 (chipped/weathered painted steel) |
| 6 | `MAT_CONCRETE` | 90 | City roads, sidewalks, skyscrapers, bunkers, refinery, carrier | Poly Haven CC0 (poured weathered concrete) |
| 7 | `MAT_FOLIAGE` | 13 | Trees, palms, ferns, grass patches, bushes | Poly Haven CC0 (leaf vein micro-detail) |
| 8 | `MAT_RESIN` | 16 | LV-426, Terraformation, Hive World, Chimera biomass | **Nano Banana Pro** (biomechanical ribbed resin) |
| 9 | `MAT_SKIN` | 35 | Infected, raptors, rex, squids, procedural faces, civilians | **Nano Banana Pro** (organic skin/scales/pores) |
| 10 | `MAT_GUNMETAL` | 253 | Weapons, machines/androids, tank guns, refinery pipes, drones | Poly Haven CC0 (brushed dark oiled steel) |
| 11 | `MAT_BARK` | 13 | Conifers, jungle trees, dead trees, street trees, logs | Poly Haven CC0 (deep furrowed tree bark) |
| 12 | `MAT_ROCK` | 10 | Boulders, LV-426 basalt, desert mesas, Normandy cliffs | Poly Haven CC0 (fractured volcanic rock/basalt) |
| 13 | `MAT_CAMO` | 15 | Procedural marines, tactical pouches, military tarps | **Nano Banana Pro** (ripstop tactical camo weave) |
| 14 | `MAT_CHITIN` | 4 | Xenomorphs, scarabs, mantis, hive queen, tyrants | **Nano Banana Pro** (glossy wet exoskeleton plates) |
| 15 | `MAT_TWILL` | 17 | Police/officer uniforms, procedural clothing | Poly Haven CC0 (fine diagonal uniform twill) |
| 16 | `MAT_MOLDED` | 25 | Officer carbine, modern polymer rifles, tactical gear | **Nano Banana Pro** (stippled gun polymer) |
| 17 | `MAT_ANODIZED` | 22 | Weapon receivers, optics, aircraft/drone frames | Poly Haven CC0 (bead-blasted matte aluminum) |

*(Layer 18 `MAT_RIPPLE` is the mathematical wave train for water shaders and stays procedural.)*

---

### Phase 2 — Splitting Overloaded Materials (New `MAT_*` Layers)
Right now `MAT_PLAIN` (345 uses), `MAT_PAINT` (293 uses), `MAT_CONCRETE` (90 uses), and `MAT_WOOD` (44 uses) cover very different real-world surfaces. `Vertex.color[3]` is a `u8` (up to 255 materials), so adding 10–12 targeted layers unlocks huge visual variety without changing vertex size or adding UV attributes:

| Proposed Layer | Replaces | Models / Maps That Upgrade | Best Source |
|---|---|---|---|
| `MAT_ASPHALT` | `MAT_CONCRETE` on roads | `NEON SQUARE`, `WALL STREET`, `BIG CITY`, `TOWN`, `HOSPITAL SIEGE` streets | Poly Haven CC0 (cracked tarmac/asphalt) |
| `MAT_FINE_WOOD` | `MAT_WOOD` / `MAT_PLAIN` on interiors | Desks, tables, chairs, wardrobes, bookshelves (`furniture.rs`, `rooms.rs`, `town.rs`) — also noted in `PENDING.md`! | Poly Haven CC0 (varnished oak/walnut grain) |
| `MAT_RUBBER` | `MAT_PLAIN` on wheels | All 20+ vehicle tires (`chassis.rs`, `fleet.rs`, `family.rs`, `traffic.rs`), boots | Poly Haven CC0 (ribbed tire rubber) |
| `MAT_RUST` | `MAT_PAINT` on wrecks | Burnt cars, tank wrecks, barrels, barbed wire, abandoned trucks, Normandy obstacles | Poly Haven CC0 (corroded oxidized iron) |
| `MAT_SAND` | `MAT_TERRAIN` on coasts/desert | `OMAHA BEACH`, `RED MESA`, `OPEN SEA` islands, `Custom` sand | Poly Haven CC0 (wind-rippled sand) |
| `MAT_SNOW` | `MAT_PLAIN` on snow/ice | `ANTARCTICA` ground & ice blocks, `Custom` snow/ice | Poly Haven CC0 (granular packed snow/ice) |
| `MAT_METAL_PLATE` | `MAT_GUNMETAL` / `MAT_PAINT` | Dropship hull, starship (`HIVE WORLD`), APC, tanks, containers, carrier deck | **Nano Banana Pro** (riveted/diamond-plate industrial steel) |
| `MAT_FABRIC` | `MAT_CLOTH` on interiors | Sofas, beds, armchairs, rugs, office chairs (`furniture.rs`, `rooms.rs`) | Poly Haven CC0 (upholstery fabric) |
| `MAT_CARDBOARD` | `MAT_PLAIN` on supplies | Cardboard boxes, ration boxes, pallets, shop goods (`food.rs`, `furniture.rs`) | Poly Haven CC0 (corrugated cardboard) |
| `MAT_TILE` | `MAT_CONCRETE` / `MAT_PLAIN` | Hospital floors, kitchens, bathrooms, market floors (`town.rs`, `rooms.rs`, `siege.rs`) | Poly Haven CC0 (ceramic grid tiles) |
| `MAT_FLESH` | `MAT_SKIN` on horror maps | `CHIMERA OUTBREAK` brood sacs, heart, amalgam, biomass, infected gore | **Nano Banana Pro** (wet fibrous organic tissue) |

---

### Phase 3 — Optional UV-Mapped / Decal Assets (Future, Requires Engine Extension)
Not needed for Phases 1–2, documented for later evaluation:
- **Billboards & Storefront Signs** (`NEON SQUARE`, `WALL STREET`, `BIG CITY`, `TOWN`): custom sci-fi/retro ads & shop signs generated with Nano Banana Pro.
- **Additional Textured Characters**: dedicated female tactical marine/officer/medic Rocketbox or custom avatars (`PENDING.md`), WW2 uniform textures, and textured zombie variants.
- **Vehicle Decals / Markings**: police stripes, ambulance crosses, military stars/numbers on tanks and dropships.

---

## 4. Architecture Plan: Optional Graphics Toggle (OFF by Default)

### User-Facing Behavior
- **Default (`OFF` / `PROCEDURAL`)**: The game boots with the current procedural textures — **identical visuals, identical RAM/VRAM, identical FPS, and zero loading overhead**.
- **Settings (`Esc` → `SETTINGS`)**: row right under `GRAPHICS: TOASTER / PHOTOREAL`:
  - `TEXTURES: DEFAULT (PROCEDURAL)` ↔ `TEXTURES: HD PACK`
  - Switching works **live** without restarting the map or losing game state.
- **Sandbox Console & CLI**:
  - Console: `textures default|hd` (or `textures off|on`) for A/B screenshots and benchmarks.
  - CLI: `--hd-textures` to start with HD textures enabled.

### Memory of the material textures (BC7)
- Both arrays (20 layers of 512, albedo + roughness and normal + cavity + height) are BC7 where the GPU reads it: 14.0 MB instead of 55.9.
- `PHOTOREAL (CLASSIC)` keeps the second one in `RGBA8` (35.0 MB in all), because BC7 softens the relief a little there. It is made again when changing between that mode and the others.
- It is BC7 and not BC5: the normals share their texture with the cavity and the height, and BC5 only has two channels.
- The first start compresses them and keeps the result in `cache/`, next to the executable: 14 MB, 28 more for the exact normals of `CLASSIC` and as much again for the HD pack, each once it is used. It is made again when the code of the engine that makes them changes, and it can be deleted.
- `--rgba-textures` keeps everything as it was before, to compare captures and frame times.
- `tools/textures/pack_textures.py --wtx2 1024 OUT` writes a `WTX2` pack: BC7 with its own mips, of 512, 1024 or 2048 pixels, that goes to the GPU as it is. The embedded pack is still `WTX1` (BC3), which the engine turns into BC7: making a `WTX2` from it would lose quality twice, so it waits until the scans are packed again.

### Split Between `wiel-engine` and `wiel-rts`

#### 1. `wiel-engine` (Engine-side, reusable by any game)
- **`src/textures.rs`**:
  - Define a lightweight `TexturePack` / `LayerOverride` struct carrying pre-baked `(albedo_roughness, normal_height)` pixel buffers (or compressed PNG/raw bytes decoded on demand) for any subset of `0..LAYER_COUNT`.
  - Add `ProceduralTextures::apply_pack(&mut self, queue: &wgpu::Queue, pack: Option<&TexturePack>)`:
    - When `Some(pack)`: uploads the HD layers (and generates mipmaps via existing `upload_with_mips`) into the existing `albedo_roughness` and `normal_height` `D2Array` textures.
    - When `None`: restores the procedural layers using existing `build_layer`.
  - Optional (Phase 2): add new `MAT_*` constants to `types.rs`, `common.wgsl::material_params`, and procedural fallback synthesizers in `textures.rs`.
- **`src/renderer.rs`**:
  - Expose `pub fn set_texture_pack(&mut self, pack: Option<&TexturePack>)` on `Renderer`.
  - No new pipelines, no new bind groups, no extra draw calls, and zero shader branching cost — the GPU simply samples the swapped `D2Array`!

#### 2. `wiel-rts` (Game-side)
- **Offline Asset Pipeline (`tools/textures/`)**:
  - `fetch_cc0.py`: Downloads curated CC0 textures (512x512 or 1K) from Poly Haven / ambientCG APIs and records exact asset IDs + CC0 provenance in `assets/textures/SOURCES.md`.
  - `pack_textures.py`: Processes both downloaded CC0 maps and Nano Banana Pro PNGs:
    - Resizes to `512x512` (matching `TEX_SIZE` so VRAM stays identical to procedural mode; optional `1024x1024` tier later).
    - Normalizes albedo to neutral `0.5`-centered modulation so vertex colors remain faithful.
    - Packs `albedo_roughness` (RGBA) and `normal_height` (Normal XY, Cavity AO, Height) and writes compact compressed `.wtx` or PNG files into `assets/textures/`.
- **Storage & Binary Size**:
  - 18 layers × 2 maps at `512x512` PNG/compressed ≈ **5–9 MB** total (smaller than `marine.tex` at 8.4 MB).
  - Option 1 (recommended for self-contained `.exe`): Embed via `include_bytes!` (lazily decoded only when the user enables `HD PACK`, so default startup time and RAM are untouched).
  - Option 2 (optional external pack): Load `textures.wtx` from disk next to `wiel_rts.exe` if present; if absent, keep menu option disabled with `"HD PACK NOT FOUND"`.
- **Menu, Console & Tests**:
  - `src/game/menu.rs`: Add `pub hd_textures: bool` (default `false`) to `PauseMenu` and `MenuAction::ToggleTextures`.
  - `src/game/console.rs`: Add `textures default|hd` command.
  - `src/game/mod.rs`: Call `renderer.set_texture_pack(...)` when toggled.
  - `sandbox/textures_tour.txt`: Automated A/B capture script comparing `textures default` vs `textures hd` in both `TOASTER` and `PHOTOREAL` across `EARTH`, `WALL STREET`, `TOWN`, `LV-426`, and `OMAHA BEACH`.

---

## 5. Performance & Memory Impact Estimate

| Metric | `TEXTURES: DEFAULT` (OFF) | `TEXTURES: HD PACK` (ON, 512x512) |
|---|---|---|
| Extra draw calls | 0 | 0 |
| Extra shader instructions | 0 | 0 |
| Extra GPU VRAM | 0 MB | 0 MB (reuses the exact same `512x512` `D2Array`!) |
| Extra CPU RAM | 0 MB | ~0 MB after upload (decoded buffers dropped immediately) |
| Binary size increase (if embedded) | 0 MB | ~5–9 MB (18 layers) / ~9–14 MB (29 layers) |
| FPS impact on UHD 620 | 0% | ~0% (identical texture resolution & sampling) |

---

## 6. Suggested Execution Order

1. **Prototype 4–6 core materials first** (Concrete, Asphalt/Stone, Wood, Painted Metal, Terrain, Alien Resin — mixing Poly Haven CC0 + Nano Banana Pro) and inspect them visually.
2. **Engine hook** (`wiel-engine` branch `feat/texture-pack`): add `TexturePack` + `Renderer::set_texture_pack` (testing locally with `../engine-test`).
3. **Game toggle** (`wiel-rts` branch `feat/optional-textures`): wire `Esc` menu (`OFF` by default), `textures default|hd` console command, and embedded lazy-decoded pack.
4. **Full Phase 1 pack** (all 18 layers) + `sandbox/textures_tour.txt` A/B comparison on real GPU.
5. **Phase 2 material splits** (`MAT_ASPHALT`, `MAT_FINE_WOOD`, `MAT_RUBBER`, `MAT_RUST`, `MAT_SAND`, `MAT_SNOW`, `MAT_METAL_PLATE`, `MAT_FABRIC`, `MAT_CARDBOARD`, `MAT_TILE`, `MAT_FLESH`).
