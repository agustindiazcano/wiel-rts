# Antique Ceramic Vase 01 — optional Studio art specimen

A standalone decorative asset for inspection in Wiel Studio only. It is not registered as a game model, changes no runtime or shared renderer code, and has no verified gameplay or hardware FPS result.

Original artwork: [Antique Ceramic Vase 01](https://polyhaven.com/a/antique_ceramic_vase_01), James Ray Cock, Poly Haven, [CC0 1.0](https://polyhaven.com/license). The derivative retains the source floral transferware, glaze/crackle texture and original 1K diffuse, normal and ARM maps. Official source files and digests are in source-pins.json. The model is grounded in Y-up coordinates, approximately 0.255 × 0.440 × 0.255 m. Geometry was simplified offline using Blender 4.3.2, retaining the source UVs and material.

| Model | Triangles | Vertices | Bytes | Silhouette IoU vs reference |
|---|---:|---:|---:|---:|
| Grounded 2K source | 9,408 | 5,024 | 1,163,568 | 1 |
| Medium 2K | 4,704 | 2,614 | 1,058,220 | .998588 |
| Economy 1K (included) | 2,352 | 1,341 | 364,816 | .995755 |

Economy reduces triangles by 75% and encoded asset bytes by 68.65% relative to the 2K reference. The native six-view silhouette IoU is 99.58%; some fine crackle detail and rim smoothness are lost. All four tested versions passed the standalone native validator; independent geometry checks found no degenerates or nonmanifold edges. SHA-256 of economy asset: `2f4792393bb98cfa792d45ebf8c018aa003903120d49a94b88bbe6cb541163f6`.

[Actual native 6-view comparison](comparison.jpg), captured using the unchanged Wiel Studio standalone CLI from 3ad1c3af7ffb1c972db607baa097b6dcc237e20b. Its source tree was verified unchanged at 10e39800705307e226615a95230c0cf5f04a9d0f. Mesa llvmpipe CPU software Vulkan, 1536×1024 six-view output. This records a real Studio render, not a game screenshot. Validation fields are in validation.json; machine-specific paths were omitted.
