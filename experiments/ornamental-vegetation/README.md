# Independent ornamental vegetation study
This folder is an isolated artist asset experiment. It does not register or
replace any of the game's models, change its renderer, shadows, cover or
visibility logic, or alter its build. The high-detail source is **not** a
runtime-ready asset.

## Geometry budgets and actual preview
Two older stylized art-mesh references expose three independently authored
visual detail levels. The tree has 784 / 604 / 496 triangles and the palm
336 / 218 / 154. Two Rust tests passed against the current generic engine
checkpoint (including the standalone manifest with the exact engine source
substituted as a local path; the git checkout itself was not cached offline); six PLYs exported and actual neutral Cycles gallery previews
rendered. These low-budget meshes are visibly stylized and are not an
acceptable photoreal close-up.

A separate seeded high-detail Blender asset uses tapered branch sweeps,
asymmetric phyllotaxis, twig bifurcations, a shared curved leaf mesh, natural
smaller leaf scales, bark microrelief and partial leaf transmission.
The latest prototype instantiates 8,424 leaves from **one** 10-quad
(20-triangle) mesh, about 168,480 leaf triangles plus the branches.
735 branch sweeps include roots and small twigs. The 900×900, 80-sample
Cycles CPU render completed in 59.06s (Blender reported peak 369.67 MiB).
Two prior attempts had oversized leaves or overly sparse branchlets; the
remaining issues are a regular young-tree silhouette and no measured
species texture calibration. Not a photographic-realism certification.

The large-detail source is intended only for offline asset look development
and future artistic texture baking. A separate, bounded texture/geometry
budget must be evaluated before any real-time use. No physical GPU FPS or
gameplay testing was performed.

## Reproduce
From this directory:
```sh
cargo test
cargo run -- /tmp/vegetation
blender -b --factory-startup --disable-autoexec -t 2 --python render.py -- /tmp/vegetation
blender -b --factory-startup --disable-autoexec -t 3 --python detailed_tree.py -- /tmp/vegetation
```
Optional Blender 4.3+ used for neutral preview, no online service.

Primary art references:
- [Wang et al., Real-time rendering of plant leaves](https://graphics.cs.yale.edu/publications/real-time-rendering-plant-leaves)
- [Prusinkiewicz et al., Positional plant modeling](https://www.algorithmicbotany.org/papers/positional.sig2001.html)
- [Procedural Neural Shading of Mesoscale Detail, SIGGRAPH Asia 2026](https://doi.org/10.1145/3829340.3842341), for a future texture-statistics approach.
