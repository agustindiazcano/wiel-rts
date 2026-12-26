# Optional photographed interior floors (WTX1)

Two **opt-in** neutral architecture material variants; the original HD pack and all runtime defaults remain unchanged. Oak offers more subdued long planks; parquet has clearly staggered short planks, but is pale at grazing incidence. The current rustic material remains available.

## Try the variants

From the repository root, compose a *new* HD pack with exactly the same format,
length, layer order and all other layer bytes. The tool intentionally refuses to overwrite any path:

```sh
python tools/textures/compose_floor_variant.py assets/textures/hd_pack.wtx assets/textures/variants/parquet-floor.wtx /tmp/parquet-hd.wtx
python tools/textures/compose_floor_variant.py assets/textures/hd_pack.wtx assets/textures/variants/oak-floor.wtx /tmp/oak-hd.wtx
python tools/textures/test_floor_variants.py
```

These are optional content assets for the existing WTX1 pack path; they do not
change the embedded pack, select a new runtime default, or introduce a shader.
The standalone renderer witness loaded each single-layer asset through the
existing engine texture-pack API; no gameplay or hardware GPU benchmark was run.

## Source and reconstruction

* [wood_floor](https://polyhaven.com/a/wood_floor), Dimitrios Savva, CC0, 1.7 m source width.
* [wooden_floor_01](https://polyhaven.com/a/wooden_floor_01), Charlotte Baglioni / Rico Cilliers, CC0, 2 m source width.

Source 1K JPG diffuse (sRGB), normal (OpenGL), displacement and roughness files:
[oak source manifest](https://api.polyhaven.com/files/wood_floor),
[parquet source manifest](https://api.polyhaven.com/files/wooden_floor_01).
Rename them `oak-diff.jpg`, `oak-normal.jpg`, `oak-height.jpg`, `oak-rough.jpg`
and `diff.jpg`, `normal.jpg`, `height.jpg`, `rough.jpg` respectively. Hashes are
checked by the offline builder. NumPy and Pillow are required for rebuilding only.

```sh
python tools/textures/build_floor_variant.py oak /path/to/maps /tmp/oak-floor.wtx
python tools/textures/build_floor_variant.py parquet /path/to/maps /tmp/parquet-floor.wtx
```

The diffuse map is downsampled in linear light and normalized to preserve
the existing vertex tint. Normal Y is converted to the engine's image row
convention; the source normal is renormalized. Relief is a deliberately bounded
parallax proxy, not a calibrated millimeter measurement. AO is neutral, rather
than invented. Roughness is clamped to [0.32, 0.81] (parquet is therefore mostly
0.32); the floor's existing 1.176 m repeating coordinates imply rescaled source
widths (oak ~69%, parquet ~59%). Both assets are 512x512 compressed BC3 with
the existing WTX1 encoder, changing only RGB565 endpoint rounding locally.

## Validation at game engine pin v0.1.9

Independent native renderer witnesses on 960x540 software Vulkan. Room, detail
and grazing views share geometry, camera per view, lighting and vertex tint.
Warm comparisons each use 11 draws / 2,704 submitted triangles. No claim of
GPU speedup. Restore reproduced the procedural baseline byte-for-byte on all
three screenshots. Both composed packs equal the original 9,437,272-byte
size, with only layer 2 changed. Current HD wood roughness is 0.87843 everywhere
and 99.9977% of height texels are 255; source-map bit depth is a possible cause
but has not been established for existing maps.

BC3 versus corresponding raw variants on the final image: RGB mean absolute
error (0–255 codes), room/detail/grazing: oak 0.169/0.666/0.269; parquet
0.212/0.829/0.375. 95th percentile <=3 codes. The result is a material option,
not proof of photorealism, nor an evaluation of the entire game. Both need
review on hardware and across the actual interior lighting before changing any
default. Existing sources and unrelated layers remain untouched.
