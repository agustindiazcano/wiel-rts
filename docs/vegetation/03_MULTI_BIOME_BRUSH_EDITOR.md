# Multi-biome vegetation brush for the map editor

The proposed brush paints grassland, crop rows, forests, and jungle with immediate feedback on density and rendering cost. It serves both interactive users and deterministic editor agent commands. Inventory existing brush, undo, map schema, and agent-patch behavior before choosing integration points.

## Chunk data

A 1024×1024 m map contains a 16×16 grid of 64×64 m chunks. The proposed texel resolution is 0.5 m, giving 128×128 texels in each of two RGBA8 layers.

- biome_splat stores weights for four micro species mapped by a local u8[4] palette. Define palette replacement and neighbor reconciliation to preserve the appearance at chunk boundaries.
- density_maturity_furrow stores density, maturity/height, agricultural row angle (0–255 over 0–π), and exclusion in RGBA order. Zero exclusion means blocked and 255 means permitted. Treat row angle as axial data when blending across the wrap boundary. If painted trample must persist independently, give it its own state.
- Persistent trees, palms, shrubs, and large ferns use a 20-byte serialized record: local XZ u16×2 (roughly millimeter precision), Y f32, yaw and scale u16 each, species ID and flags/tint u16 each, and a u32 seed. Give placed items stable identities for deterministic edits and gameplay across save/reload. Choose how height anchoring reacts to a subsequent terrain edit.

Mark only touched chunks dirty and update changed texture regions and instance ranges. Keep explicit allocation and upload counters for large strokes and avoid unbounded rebuild or decompression on the render thread.

## Brush modes

| Mode | Writes | Typical use |
| --- | --- | --- |
| Biome brush | Raster weights and macro instances using a preset | Paint an entire forest or jungle |
| Micro brush | Raster density and blend | Retouch clearings and fade at roads |
| Macro brush | Spaced persistent instances | Place a species without overlapping trunks |
| Crop/furrow brush | Row angle, crops, density | Use drag direction or a fixed row grid |
| Selective erase | Chosen species, biome, or layers | Make clear routes or buildable ground |
| Exclusion | Reversible mask for micro and eligible macro plants | Suppress growth on roads, spawns, or plazas |
| Sculpt | Height, maturity, or authored trample | Create dried borders or pre-existing paths |

## Brush parameters

- Radius 0.5–60 m. Choose flat, linear, or smooth falloff. Integrate strength over brush motion, starting at 0.05–1.0 per second, and permit painting toward a target density such as 60%.
- Enforce minimum spacing across chunk boundaries. Candidate rules are 5.5 m between oaks and 1.2 m for a shrub near an oak. Bias eligible small plants toward the ground normal by up to 0.6 while retaining upright trunks and wheat.
- Apply slope filters (wheat 0–14°, pine 0–38°, grass 0–45°), altitude limits (reeds −0.3 to +1.2 m relative to water, mountain pine above 35 m), water distance (dry trees beyond 15 m), and compatible ground. Add configurable road, building, and navigation margins such as 1.5 m.
- Show the per-chunk macro budget in the preview and define the deterministic result of a stroke that reaches capacity. Avoid replacing an authored plant without the configured replacement rule.
- Normalize neighboring raster weights at biome boundaries. Let replace_existing vary from 0% (mix) to 100% (replace within the brush core). Ensure user and agent paths generate matching results from identical stroke inputs.

## Declarative preset example

    {
      "id": "biome_temperate_farmland",
      "display_name": "Temperate Farmland and Woodland Edge",
      "micro_layers": [
        {
          "asset": "veg_crop_wheat_mature",
          "weight": 0.85,
          "furrow_mode": true,
          "furrow_spacing_m": 0.65,
          "slope_max_deg": 14.0
        },
        {
          "asset": "veg_grass_blade_short",
          "weight": 0.15,
          "furrow_mode": false,
          "slope_max_deg": 35.0
        }
      ],
      "macro_layers": [
        {
          "asset": "veg_temp_tree_oak_a",
          "density_per_100m2": 0.12,
          "min_spacing_m": 7.0,
          "scale_range": [0.85, 1.25],
          "slope_max_deg": 28.0,
          "edge_only": true
        },
        {
          "asset": "veg_grass_bush_low_a",
          "density_per_100m2": 0.6,
          "min_spacing_m": 2.2,
          "scale_range": [0.75, 1.15],
          "slope_max_deg": 35.0
        }
      ],
      "wind_profile": {
        "base_speed": 4.5,
        "gust_strength": 0.65,
        "direction_deg": 35.0
      }
    }

## Editor feedback

1. Normal view and budget HUD with micro/macro instances, LOD counts, triangles, impostors, and estimated resident bytes.
2. Density heatmap by 64 m chunk.
3. Overdraw heatmap, for example additive accumulation with a visible warning above four layers. Run timed trials with diagnostic passes disabled.
4. Visualize interaction direction and trample. Allow a test entity or effect in editor preview.
5. Display wind direction and gust strength.
6. Color LODs and show culled counts by reason, including Hi-Z.

## Undo, persistence, and controls

One stroke corresponds to one undoable operation. Candidate storage is dirty chunks or changed subrectangles with before/after data. A 128² RGBA8 plane is 64 KiB before compression. Two planes, the before/after history, and multi-chunk strokes all count toward the editor memory budget. Test the proposed LZ4 snapshots and the goal of 50 steps within 10 MiB. Bound or defer compression work if it affects input latency.

A candidate map layout uses foliage_manifest.json for versioned palettes, species and wind, with foliage_chunks.bin as an indexed table of compressed chunks. First compare this with the current custom-map layout and preserve round trips for older maps. Validate records and offsets, fall back to an empty layer for legacy saves, and choose commit semantics that survive an interrupted write. Compare one-file reads with partial reads during long camera flythroughs.

Candidate bindings for the vegetation tool: B biome brush, E selective erase, bracket keys or Shift+scroll for radius, Ctrl+scroll for strength/density, R+drag for row angle, Alt+click for eyedropper, T for preview squad, and Ctrl+Z/Ctrl+Y for undo/redo. Check the existing editor key map before assigning them.
