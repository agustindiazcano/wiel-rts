# Neutral fruit display geometry

This changes the actual decorative `fruit_pile()` source only (plus private asset-local helpers, focused tests and documentation). No model registration, position of the stand, placement, collision, shared material/pipeline, or gameplay changes. Existing MAT_PLAIN and per-instance tint remain. Baseline main 8b3a81de0e9735307820b17f7409b6c93bbef2a0; exact engine v0.1.9.

## Research

- Curvature-aware adaptive Bézier tessellation (2021): https://diglib.eg.org/items/c192024d-02cd-4ae9-b858-a91191974e3e. Reports tessellation efficiency at a specified bound; this work uses its curvature-allocation principle, not that method's formal guarantee.
- Curvature-smoothed adaptive remeshing (2022/2024): https://doi.org/10.1109/TVCG.2022.3227970. Relevant for distributing resolution; full remeshing unnecessary for analytic fruit.
- Robust high-to-low meshing SIGGRAPH 2023: https://doi.org/10.1145/3592396. Offset/simplify pipeline is not used for this analytic tiny model.
- Appearance-driven modeling (2021): https://research.nvidia.com/labs/rtr/publication/hasselgren2021diffmodeling/. Differentiable image-space optimization not adopted on CPU-only machine. Improving shape first and preserving fixed budget is more useful here.
- Textured simplification (2025): https://arxiv.org/abs/2409.15458v2. Separate UV correspondence helpful for scanned assets, not used on current tintable vertex-only fruit.
- Real shape reference: Renee Comet / NCI Visuals Online ID 2632, 1994, public domain, https://commons.wikimedia.org/wiki/File:Apple_(1).jpg (download SHA1 13027f1f2433822a7025a6dc0c4290cc0c125bd9). Not an aligned photograph, calibrated measurement or copied geometry.

## Geometry

Original 80 fruit centres, seed/jitter, tilt and layout retained. Replace pointed periodic blob rings with a bounded analytic meridian. Radius ~cos(phi)(1+.045 sin(phi)); vertical profile includes a bounded high-power term to form upper and lower dimples. C1 equator and analytic tangent normal, signed oriented compact topology, with true pole fans. Meridian latitudes initially optimized using 65×65 barycentric samples of parameter interpolation and held-out dimple coefficients: 6/8/7 upper rings optimized maximum sampled deviation ~8.154 mm vs ~9.09 mm uniform, RMS ~5.18 vs ~5.61 mm. This is a sampled analytic reference comparison, not certified Hausdorff or actual final bounded shape error. A 5/10/6 allocation was worse, as was mere meridian-only optimization on total 3D error. Do not overstate the gain.

52 lower fruits use 6/6/6 rings (36 triangles); 28 upper fruits use 6/8/7 rings (42) and a 12-triangle closed miniature stem. The local shape is scaled about the unchanged centre to stay inside each original discrete sampled fruit AABB. Negative-y vertices separately restore the old lower AABB exactly to avoid extra visual support gaps. The stem is intentionally small, not resolved woody microgeometry. Material/tint remains unchanged, and local offline AO follows the original static MeshBuilder policy using packed normals; no shared engine code or new runtime computation.

Four render iterations: v1 flat faceted fans and 4964 vertices rejected; v2 analytic normals but expanded old envelope rejected; v3 reduced vertices within envelope but elevated lower bound slightly (up to 4.84 mm); v4 fixes lower envelope. Independent QA confirms visible incremental rounding and stems at macro and wide/TOASTER; still stylized, angular at macro and not realistic fruit skin.

## Measured evidence

80 decorative fruits, raw 3360→3384 triangles (+0.71%, cap 3400), 2240→1908 vertices (−14.82%). Candidate 5076 undirected edges all multiplicity 2, closed oriented components (52 bodies 20 vertices/36 tris, 28 bodies 23/42 and 28 stems 8/12), no invalid indices or degenerate triangles, quantized normals near unit, positive signed volumes. Every fruit contained within prior discrete AABB to ≤3e−8 m rounding, lower Y bound restored ≤2e−8 m. Geometry/placement of stand unchanged; no claim of calibrated support contact or collision.

Native exact engine v0.1.9 SwiftShader Vulkan (software, no hardware GPU benchmark), fixed size 960×720 and identical camera/lighting/tint: matched whole, close macro, held-out side, TOASTER. Draws 11→11 photoreal preset, 4→4 toaster; submitted triangles 8216→8264 and 4108→4132 (includes actual decorative scene and passes). Two focused Rust tests passed, combined 19 scoped Rust tests including exact integrated mesh equality across previously reviewed furniture and fruit. Visual Realism Gate 4 manifests EVIDENCE_REVIEWED for stylized target; independently reviewed, not photoreal or functional gameplay. No merge, no API costs.
