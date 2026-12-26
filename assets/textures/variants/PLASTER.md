# Optional metric-scale white plaster wall study

**Isolated neutral architectural material only.** This is a single-layer
WTX1 file for the existing renderer fixture. It does **not** replace the
embedded HD pack or any production material. MAT_PLAIN is shared by other
objects in the game, so a dedicated architectural wall material and
hardware review are required before deployment. Do not apply this pack
globally as an interior wall replacement.

## Why the study

At engine v0.1.9, the plain material uses 4 repeats per meter (0.25 m per
tile), with no parallax displacement. The stock procedural material looks
like fine polymer stipple; the optional HD layer uses Grey Plaster, whose
weathered marks and incorrect 1 m -> 0.25 m feature scale produce prominent
repetitive vertical striping in the neutral wall fixture. Its height channel
is almost entirely saturated, but height does not drive displacement in
this material. This study targets visible color and normal detail rather
than claiming a displacement fix.

Source: [White Plaster 02](https://polyhaven.com/a/white_plaster_02), Rob
Tuytel, CC0, 1 m × 1 m physical repeat. Four official 2K JPEGs (diffuse,
OpenGL normal, roughness, displacement), verified by manifest MD5 and
SHA-256; the exact SHA-256 values are enforced by the builder. Source
[manifest](https://api.polyhaven.com/files/white_plaster_02). Rename the
verified 2K files to `white_plaster_02-diff.jpg`, `white_plaster_02-normal.jpg`,
`white_plaster_02-rough.jpg`, `white_plaster_02-height.jpg`.

Primary technical references:

- Moisan, *Periodic plus Smooth Image Decomposition* (2011),
  [DOI 10.1007/s10851-010-0227-1](https://doi.org/10.1007/s10851-010-0227-1),
  [author implementation and paper](https://helios2.mi.parisdescartes.fr/~moisan/p%2Bs/).
- Oren and Nayar, *Generalization of Lambert's Reflectance Model* (1994),
  [DOI 10.1145/192161.192213](https://doi.org/10.1145/192161.192213).
  The measured plaster example motivates matte, rough diffuse appearance;
  the paper's rough diffuse slope parameter is not a GGX roughness map.
- [Microsoft BC block formats](https://learn.microsoft.com/en-us/windows/desktop/direct3d10/d3d10-graphics-programming-guide-resources-block-compression)
  and [Intel fast CPU DXT compression](https://www.intel.com/content/www/us/en/developer/articles/technical/fast-cpu-dxt-compression.html).
  Our offline endpoint search is independently implemented against the
  repository's existing decoder convention.

## Method

The 16 nonoverlapping 512×512 source patches are ranked by low-frequency
linear luminance variation plus a seam penalty; fine contrast must be at
least the collection's 25th percentile. Winner (1536,1536) covers exactly
0.25 m at native source sampling. The periodic-plus-smooth Poisson solution
removes the boundary contribution from linear RGB, scalar roughness/height,
and oriented normal slopes. Further attenuate only the coarse (24 px
Gaussian) albedo component by 70% to reduce the tile's recognizable
large-scale signature while preserving fine granular structure. This tile
still repeats; neither method guarantees non-repetition.

The source OpenGL normal map's Y slope is converted to the engine's
image-row convention; normalize after reconstruction and use a declared
0.65 slope strength to avoid overly abrasive clean-interior relief. This
is artistic attenuation, not measured plaster surface displacement. Source
roughness is bounded to [0.55,0.98], AO remains neutral, and mean linear
albedo modulation preserves the existing mesh tint.

BC3 compression first uses the **unmodified existing game encoder**.
A bounded offline RGB565 endpoint search (rounded bounding-box seeds,
principal-component axis, constant-color seed, four alternating
least-squares refinements) retains the starting block unless actual decoded
RGB squared error strictly improves. Normal-map blocks also require
nonincreasing angular squared error. All alpha blocks stay byte-identical.
No file size, runtime shader, texture layer count, GPU lookup or default
behavior changes.

## Reproduce

Requires Python with NumPy, Pillow and SciPy locally, and the exact verified
source maps. This does not download anything or overwrite existing files.

```sh
python tools/textures/build_plaster_variant.py /tmp/plaster /tmp/plaster/white-crop-matte-final.wtx \
  --raw /tmp/plaster/white-crop-matte-raw.wtx \
  --stock /tmp/plaster/white-crop-matte-original.wtx
python tools/textures/extract_plain_wall.py assets/textures/hd_pack.wtx /tmp/plaster/current-hd-wall.wtx
python tools/textures/test_plaster_variant.py
cargo run --manifest-path tools/plaster-witness/Cargo.toml -- /tmp/plaster \
  current-hd-wall white-crop-matte-raw white-crop-matte-original white-crop-matte-final
python tools/textures/measure_plaster_witness.py /tmp/plaster/native
```

The current provided file is `assets/textures/variants/white-plaster-wall.wtx`
(524,308 bytes, identical byte count to the old single-layer compressed
fixture). Rebuilding twice with the pinned source and local tools yielded
SHA-256 `145bdc84cd9e2cdda8a3e9f85728228ee5c1b5748b672c6fdd2938117a75d525`.

## Results and limits

Five unit tests pass (seam function, deterministic no-regression compression,
alpha preservation, restricted layer extraction, exact asset identity).
Independent native software Vulkan renderer v0.1.9 review accepted the
incremental clean interior appearance: repetitive HD stripes are removed
while fine plaster granularity remains in macro/grazing views. No
calibrated measured BRDF, physically exact displacement, nonrepetition
guarantee, photorealism certification, GPU speed or gameplay claim.

- Source crop wrap/interior luminance-gradient ratios: 1.267 / 1.615
  → 0.497 / 0.696.
- Same raw candidate compressed using stock vs refined endpoint search:
  albedo RGB-code RMSE 3.773 → 3.505; normal RGB-code RMSE 6.153 → 4.795;
  angular RMS 4.817° → 3.752° (22.1% lower). Every block is nonworse by
  its explicit error criteria, all alpha bytes unchanged.
- Wall-only straight-on repeat witness: projected tile period 79.90 pixels;
  after quadratic detrend, first six Fourier harmonics of mean column and
  row profiles in the frozen ROI (display codes RMS) old HD
  1.954 / 0.508, candidate 0.263 / 0.192. Targeted repeat-contrast
  diagnostic, not a general photo-quality metric.
- Actual native RGB-code RMSE against same raw material, stock-compressed
  → refined-compressed: repeat 0.826 → 0.519; room 0.588 → 0.389;
  macro 1.700 → 0.989; grazing 1.754 → 1.743; heldout 0.859 → 0.740.
- All five decoded restoration shots exactly equal the procedural
  reference. Defined floor control ROI identical. Warm studio comparisons
  11 draws and 248 submitted triangles; no extra geometry or lookup.

See `tools/plaster-witness/witness-metrics.json` for the exact diagnostic
numbers. No game default, renderer shader or unrelated pack entry changes.
