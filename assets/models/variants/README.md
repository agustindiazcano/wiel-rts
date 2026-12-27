# Optional broadleaf decorative plant

This is an **optional neutral art witness** for the existing engine GLB importer,
not a replacement for the procedural plant, a new default, or a new gameplay
asset registration. It is a different botanical shape from the stock plant.

Source: [Potted Plant 02](https://polyhaven.com/a/potted_plant_02), Rico Cilliers,
CC0 1.0. The original 69,806 single-sided triangles and 1K maps are listed and
pinned to exact bytes in `tools/botanical-variant/sources.json`. The model has
a separate alpha-mask map; the native vertex-only GLB importer does not read
UV texture masks. This witness keeps the sculpted leaf outline with the
approximation of nearest alpha-valid diffuse color. It does not claim an
exact masked silhouette. The source UVs are used only in the offline bake.

## What changed

- Blender collapse of separately budgeted leaf and pot meshes.
- 1,200 leaf triangles duplicated with reversed winding to retain two-sided
  visibility in the existing native opaque path. 600 pot triangles and 84
  smooth, dark radial soil triangles. The highly tessellated original soil was
  replaced because collapse left visible artifacts.
- Vertex colors in linear light derived from the original diffuse photographs.
  Normal and coordinate transforms are explicit. The pot is centered at the
  origin, bottom at y=0; the broadleaf is rescaled nonuniformly to 1.10 m tall
  and bounded by a 0.73 m envelope. This rescaling is not a measured botanical claim.
- `plain.botanical` is a supported existing material name. The GLB node is
  `potted_plant_broadleaf`, not mapped into any existing game slot. No changes
  to the renderer, default potted plant, catalog or game systems.

## Reproduce (offline after source maps have been downloaded)

Save the verified files at the paths in the source manifest inside a scratch
directory, then from the repo root:

```sh
python tools/botanical-variant/verify_source.py /tmp/plant
blender -b --factory-startup --disable-autoexec -t 4 -P tools/botanical-variant/decimate.py -- /tmp/plant
python tools/botanical-variant/pack_broadleaf.py /tmp/plant
python tools/botanical-variant/export_glb.py /tmp/plant/noclipplain.wpa /tmp/plant/asset.glb
python tools/botanical-variant/test_asset.py
```

Blender 4.3.2, NumPy, SciPy and Pillow were used offline. Two complete
reconstructions yielded identical GLB SHA-256
`bae813971dc58f07fcbdd940ef091e9cd29b8a4a84a98813972c231198acd18d`.
The output is 74,376 bytes, 1,951 vertices, 3,084 triangles (2,400 leaf
triangles including backside duplicates). This is a 95.6% reduction relative
to the source's triangle count, **not** an improvement in GPU frame time
and not less than the stock 932-triangle plant. It has 3.31x as many triangles
as the stock plant; retain the stock material until hardware and visibility
review. Optional only.

## Validation

- 2 asset structural tests pass: finite indexed geometry, unit normals,
  non-degenerate faces, exact bounds/identity and pinned bytes.
- Existing engine v0.1.9 `load_glb` accepted the file. Three native 960x540
  software Vulkan views compared to the stock asset. In this matched studio
  the draw count is unchanged (14); submitted triangles include the shadow
  passes. No real GPU or gameplay benchmark was conducted.
- Actual GLB versus corresponding packed witness: mean RGB error
  0.000073/0.000096/0.000196 codes (0–255) on whole/detail/held-out views;
  max error 2–3 codes due to normalized/quantized normals.
- Independent review favored the photographed broadleaf over the angular
  procedural candidates, but noted residual fragmented-looking leaf edges,
  translucent-looking backs and sparse stems. The no-mask variant removes
  additional clipping triangles; it still simplifies the source mask. This
  is a modest neutral visual alternative, not photorealism or a production
  LOD recommendation. The higher triangle variant and the five procedural
  redesigns were not selected.
