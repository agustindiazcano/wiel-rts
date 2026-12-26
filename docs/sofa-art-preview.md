# Sofa art candidate — isolated decorative review

Source baseline: `wiel-rts` main `53d4f983bb3b7ffd49b63bcaa44c4801b820e60a`, furniture blob `25dcb5287304b25b7c65d407aeafa9f943219517`. Its actual pinned engine is v0.1.9 (`a2923ec4c7769e7ee411a768462d4da8d4811a72`), used by the local isolated preview. The exact neutral sofa generator was compiled and rendered with existing materials and identical 960×540 camera, wall, floor and lighting. No gameplay, game state, physics or other models loaded into the preview. No external assets or textures were added. 

Iterations rejected: flat capped arms visibly regressed; excessive rings/loft variants exceeded the existing 1,800-triangle catalogue limit; coarse existing cloth rendered distracting grid moiré at macro; two accent pillows looked awkward. Final shape retains original arms and legs, uses selective profile samples at the padding seam, finer existing `MAT_TWILL`, and one accent pillow reformulated with sampling concentrated on its outline. The object's palette remains tintable. 

- Mesh: 1,328 → 1,764 raw triangles (+32.83%), 808 → 1,044 vertices. Catalogue 1,800 unchanged. Physical x/z bounds identical and y extent changed by 0.213 mm. Independent geometry inspection found no invalid or near-degenerate triangles. Deterministic build and material/bounds/budget test passes.
- Actual native software-rendered studio: 14 draw calls both, submitted triangles 4,056 → 5,364 including shadow passes and identical environment. Matched whole, macro and held-out camera views. This is an incremental appearance gain, not photorealism; material remains stylized, and extra geometry should be profiled on a physical GPU.
- Primary appearance reference: Irawan & Marschner, *A Surface Model of Woven Fabric*, https://doi.org/10.1145/2077341.2077352. This is a geometric/material selection approximation, not an implementation of yarn-scale scattering. Reference upholstery from Poly Haven CC0 rough linen (https://polyhaven.com/a/rough_linen), no external data used in mesh. All scene assets originate from existing procedural generators.

No GPU performance, runtime, or broader suite claim. No other game or renderer functionality modified. Review as decorative art only.

Rebased onto `8b3a81de0e9735307820b17f7409b6c93bbef2a0` after the parallel Big City interior merge. The furniture source, sofa catalogue budget and pinned engine were rechecked unchanged. No city placement or other code was altered.
