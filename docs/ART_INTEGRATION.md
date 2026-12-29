# Neutral graphics integration branch
Base: upstream main 8b3a81de0e9735307820b17f7409b6c93bbef2a0, fetched and rechecked on 2026-12-26. This branch aggregates separately reviewed decorative work only. Upstream main is not modified. The engine remains pinned to existing v0.1.9; the separately reviewed optional ceramic material is on the engine's own art/kukino-graphics-integration branch, not assigned here.

Included results:
- #53 b87f15c: sofa upholstery, native neutral fixture.
- #54 31fccfd: optional oak/parquet variants (not defaults).
- #55 d60d991: optional broadleaf plant asset (not registered).
- #56 364fb92: actual bookshelf bindings.
- #57 fdff4e6: optional neutral plaster asset and offline packing optimization (not default).
- #58 f8c9d14: actual rounded washbasin, current pinned engine material.
- #61 101bebb: actual fitted bedding and existing fine twill. Both bed widths remain within 1800 triangles.

The three overlapping files were reconciled explicitly: four nonoverlapping furniture patches applied with zero fuzz; each independently appended PENDING/LASTCONTEXT section preserved byte-for-byte from its branch. 27 of 28 unique added files retain exact Git blob hashes; the sofa preview doc has only two trailing spaces removed. No changes to placement, shared engine pin, camera, gameplay or unrelated systems.

Combined verification: 15 scoped Rust tests passed against the exact v0.1.9 public engine, including the integration equality check: all five combined emitted meshes (sofa, bookcase, washbasin, single/double bed) had identical vertex positions, packed normals/RGB/material, and indices to their separately reviewed PR versions. Eleven Python asset-only tests passed (4 floor, 5 wall, 2 botanical). Native matched stills were captured and reviewed separately on each isolated PR. Combined full game, real GPU and photo realism are not claimed. No paid services.

On future updates, fetch upstream main, reconcile into this branch without rewriting history, rerun scoped checks, preserve each isolated PR for review, and keep experimental/rejected work out.
