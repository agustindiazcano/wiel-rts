# Wooden Stool 02 — optional Studio art specimen

Standalone decorative specimen; not registered as a game model. No game runtime, renderer or shared pipeline changes and no verified gameplay or GPU FPS claim.

Original photograph-textured model: [Wooden Stool 02](https://polyhaven.com/a/wooden_stool_02), Kuutti Siitonen, Poly Haven, [CC0 1.0](https://polyhaven.com/license). Official source 1K digests are pinned in source-pins.json. This is a small footstool measuring approximately 0.26518 × 0.18193 × 0.18313 m (Y-up). Its two source primitive boundaries meet exactly. Offline Blender 4.3.2 collapse decimation preserved corner UVs and normals; the physical bounds are matched and grounded. For the optional compact derivative, the three original 1K JPEG maps were re-encoded at Q95 4:4:4. This is explicitly lossy; originals remain available through the pinned URLs.

| Variant | Triangles | Vertices | Bytes | Six-view silhouette IoU |
|---|---:|---:|---:|---:|
| 1K reference | 11,146 | 6,299 | 2,653,736 | 1 |
| Medium 1K | 5,572 | 3,372 | 2,526,628 | .998489 |
| Economy original maps | 2,786 | 1,816 | 2,460,116 | .995744 |
| Economy Q95 (included) | 2,786 | 1,816 | 1,597,120 | .995744 |

The compact derivative reduces triangles by 75.0% and encoded bytes by 39.81% versus reference. Its frozen geometry/material parameters and silhouette are identical to the economy original-map control; Q95 foreground display RGB RMSE .0042665 vs this control (about 1.09/255), p99 absolute error 3/255. Decoded normal-map angular p95 2.669°, p99 3.600°. This is not calibrated material/optical accuracy; retain the licensed original maps for other lighting/close-up uses. All versions passed the native standalone validator, with independent closed-edge/finite-attribute checks.

[Actual matched Studio detail](comparison.jpg), same software Vulkan (Mesa llvmpipe), unchanged standalone source 3ad1c3af7ffb1c972db607baa097b6dcc237e20b, checked unchanged at 10e39800705307e226615a95230c0cf5f04a9d0f. Captures are from native six-view sheets, not gameplay.
SHA-256 of included GLB: `4e414ba0d9de4a27cf3aaf66380b7b8258b0a076a7e23cae8c3ea5b75f0791fe`.
