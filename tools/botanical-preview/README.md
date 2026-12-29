# Experimental close-view decorative tree art

The game already has these sprigs as one more level of its tree
(`src/game/models/foliage.rs`); this tool keeps the first version of them. Default path, distant detail
meshes and shared shadow mesh are unchanged. The candidate replaces 117 large
leaf blades with sprigs of 585 tapered leaves and visible stems. No changes to
scene behavior, physics or input.

## Reproduce
From this directory, run:
```sh
cargo run --manifest-path Cargo.toml -- /tmp/botanical-preview --render
```
This renders four matched-camera PNGs using the game's pinned engine v0.1.5
in a neutral garden specimen scene, not a playable level. Omit --render for
geometry-only assertions and exported PLYs.

Observed on Linux software Vulkan (SwiftShader), same light/camera:
- Near mesh: 784 -> 5,464 triangles; 965 -> 7,985 vertices. Much higher cost;
  experimental and disabled by default. No real GPU or gameplay FPS measured.
- Mid mesh: 604 triangles, identical vertex data and indices.
- Far mesh: 496 triangles, identical vertex data and indices.
- The two images show a denser crown and smaller rounder blades, still stylized.
  This is not photorealism. A subsequent round should test coverage-preserving
  leaf atlases and cluster LOD against a real GPU before enabling by default.

References for further botanical refinement: Minamino and Tateno (2014),
doi:10.1371/journal.pone.0093535; Feret et al. (2008),
doi:10.1016/j.rse.2008.02.012. These inform future structure and optical
calibration; the current artistic leaf shapes do not simulate either model.
