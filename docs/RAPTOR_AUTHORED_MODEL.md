# Original authored Raptor — visual model candidate

Status: **geometry, actual posed attachment, native visual comparison and software timing gates passed**. The authored mesh is included by default via the same `authored-raptor` feature used in the tested candidate. Omitting that feature retains the old geometry; the shared neutral rig remains V6. No simulation, collision, controls, AI or other species changes. Exact release default build / CI are a separate final verification.

## Design and provenance

The actual V5 native Raptor shows a detached head/neck, angular legs and tail, and block eyes. The authored model uses a curved continuous SDF trunk/neck, elongated cranium and narrow muzzle, carved eye recesses and nasal detail, lower jaw/lip, muscular upper legs, overlapping rigid tail shells, folded small forelimbs and restrained tapered forearm quills. This is an original stylized dromaeosaur-inspired game asset, not a calibrated reconstruction of one fossil species. Its warm countershading, brown pattern and eye color are artistic interpretation, not fossil color evidence. No external mesh or texture was imported; all color is original procedural vertex paint and baked AO in the established Blender pipeline.

Anatomical references:
- Turner, Makovicky and Norell, *Feather quill knobs in the dinosaur Velociraptor*, Science (2007), DOI: https://doi.org/10.1126/science.1145076.
- Australian Museum, *Velociraptor mongoliensis*: https://australian.museum/learn/dinosaurs/fact-sheets/velociraptor-mongoliensis/.
- *Velociraptor: the state of the art 100 years after*: https://pubs.geoscienceworld.org/sgi/italianjgeo/article/144/3/460/661959/Velociraptor-the-state-of-the-art-100-years-after.

Existing rig IDs 0 torso/neck, 1 skull/jaw/eyes, 2/3 hindlegs, 4/5 tail, 6 arms remain. The original ankle-to-ball, foot, toes and sickle geometry is appended without changing a single triangle record. That lower geometry remains stylized to preserve the contact envelope; its future anatomy refinement is a separate motion/contact change. Existing material ABI and tiny iris glow remain.

## Reproducible build and geometry witness

```sh
blender -b --factory-startup -P tools/blender-lab/creatures.py -- assets/models/creatures raptor
python tools/blender-lab/verify_raptor.py assets/models/creatures/raptor.glb
cargo test --features authored-raptor raptor
```

Actual generation used Blender 4.3.2, Python 3.13.5 and NumPy 2.2.4. The installed Blender has no OpenVDB Python binding. Only the Raptor selector falls back to deterministic marching tetrahedra (six Freudenthal tetrahedra per cell, shared canonical lattice edge vertices), the same original SDF shapes, existing Blender mesh decimation and existing vertex-AO bake. Other creature generators keep OpenVDB.

- First actual generation: 7,234 triangles, rejected on 14 degenerate exported arm triangles at near-zero lattice crossings. Rejected GLB SHA-256 `ff85e2c078ce24b12d4219d8a6747f73c6e3bd914af1db41c3c1806a98d0a468`. The failure was preserved.
- Numerical correction: sign-preserving minimum absolute field magnitude 0.001 times the spatial grid step, exact zero on the outside. This is a 0.1%-voxel field regularization, not a uniform geometric displacement bound. No anatomy, triangle budget or validation gate changed.
- Corrected GLB SHA-256 `db238b950efc614bd0e89bd840414e00bace1daba8579f233442aa49675a1024`, 201,424 bytes. 7,234 authored triangles plus 96 original foot triangles = **7,330 total** (preregistered cap 8,000). The original model has 740 triangles. Higher near geometry cost is real; automatic LOD and paired native performance remain mandatory.
- Positive sampled extraction-domain margins 6.45–22.54 mm. Each actual authored exported component welds with two oppositely directed incidents per edge, positive signed volume, nonzero area (minimum 1.495188e-5 m²) and all actual triangle/shading normal directions agree. Component shells overlap intentionally at rigid joints; this is not a single global watertight union.
- Actual head z-min 0.76239085, compatible with the proposed independent V6 shared rigid cervical map terminal z=0.76. Actual neck max z=1.0380248. The neck/skull geometry is not proof of arbitrary posed contact.
- Independent rest common-interior cross section witness uses 8 axial sections × 24 radial rays at each preregistered joint: head/neck minimum radius 68.60 mm, trunk/tail 125.04 mm, distal tail 96.67 mm, shoulders 28.83/29.51 mm, trunk/hips 31.52/31.54 mm. Old foot and upper shank attachment/posed seam remain separate tests.
- Independent standalone Rust witness linked exact already compiled V5 engine and glam dependencies, built unchanged V5 and candidate `beasts.rs` in separate modules, and compared the complete ordered vertex field bytes and index bytes. Old/refactored FNV-1a both `fb9ba4059df815a0`; all 96 original lower oriented triangle records match the authored mesh suffix exactly. Actual asset has 40 tiny marked iris vertices. These are actual model records under the same compiler context, not a platform-independent floating-point hash claim.

## Preregistered native acceptance (completed)

- 9,090 fixed actual geometry poses and 405 shared attachment witnesses passed; old lower foot geometry and animation branch are unchanged. Foot contact still looks stylized; no new contact improvement is claimed. See CREATURE_AXIAL_V6_PLAN.md.
- Matched actual native A/B/C fixed poses and 240 frames per arm show a clearly attached head and improved model silhouette, plus the same-model V6 axial improvement. Independent art reviewers accepted the incremental change, not photorealism. Dark legacy feet and stylized clay-like coloration remain; the fixture reverses yaw instantly and is not evidence of natural turning.
- Actual centered RTS main draw delta at this specific camera/LOD was 740→658 triangles; measured near geometry is more expensive. Fixed ABCCBA headless software Vulkan timing passed all four comparisons; see the axial plan for actual counts and evidence. No hardware FPS claim.
