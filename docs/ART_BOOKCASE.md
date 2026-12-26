# Neutral bookcase art update

## Motivation and source

The old decorative furniture model used 85 plain monochrome boxes with
uniformly aligned spines and one arbitrarily leaning box per shelf. The
new model represents 68 volumes (58 upright, 10 horizontal) with distinct
cover and paper-edge faces, small three-face hardback spine bevels,
varied trim sizes, restrained original foil-like rules, and supported
horizontal stacks. No actual book titles, cover images, textures, or
external assets are embedded.

Illustrative dimensions in meters follow standard book trim proportions and
binding anatomy, not a calibrated manufacturing simulation:
- [Library of Congress: binding](https://blogs.loc.gov/preservation/2023/06/binding/)
- [Library of Congress: book anatomy](https://www.loc.gov/preservation/espanol/libros.pdf)
- [KDP print trim dimensions](https://kdp.amazon.com/en_US/help/topic/GVBQ3CMEQW3W2VL6)
- [KDP spine-width formulas](https://kdp.amazon.com/en_US/help/topic/G201953020)

A few thick hardcover variants use 1.9–2.8 mm cover/spine shoulders. Actual
page edges are colored faces; there are no individual paper sheets or
claim of measured paper roughness. The shelf frame, back and six wood
boards are the same as before, and the overall bounding box is identical
(1.0 × 1.90 × 0.32 m).

## Budget and verification

| Metric | Baseline | Candidate |
|---|---:|---:|
| Raw decorative mesh triangles | 1384 | 1500 |
| Raw vertices | 2256 | 2552 |
| Current catalog limit | 1500 | 1500 |
| Native studio draw calls | 14 | 14 |
| Native submitted triangles (includes shadow passes and fixed surrounding geometry) | 4224 | 4572 |

Two focused Rust tests validate deterministic output, finite/in-bounds
geometry, strictly nondegenerate faces, catalog budget, actual book
support and non-overlapping oriented envelopes. Exact native engine
v0.1.9 rendered three 960×540 fixed neutral camera views (whole, macro,
held-out side). The final refactor reproduced every decoded candidate
and baseline pixel of the pre-refactor version. Independent visual QA
approved the incremental stylized improvement and found no blocker:
the paper faces, mixed shelf layout and stacks now read as individual
books. They are still simplified models, not photographic reproduction.

The code modifies only decorative bookcase geometry and focused unit
tests. No new texture lookup, material defaults, per-frame logic, game
system, weapon/combat behavior, or hardware GPU performance claim. Native
captures used software Vulkan; no gameplay run was performed. Review
actual in-game indoor lighting and physical GPU cost before assuming a
whole-game performance result.
