# Civilian animation prototypes

Each GLB contains a textured mesh, a 15-joint skin, and three in-place loops. The source GLBs are in the parent folder.

| Asset | Idle | Walk | Run |
| --- | ---: | ---: | ---: |
| `civilian-rigged.glb` | 2.50 s | 1.00 s | 0.73 s |
| `civilian-female-rigged.glb` | 2.50 s | 1.07 s | 0.77 s |

Import either GLB in Blender and enable one track in the Nonlinear Animation editor. The clips keep the character in place. To move a character in a game, match the speed of travel to the cycle and tune contact on the target terrain.

Both characters use the Rocketbox idle as a base. The female rig adds a slight head turn and uses its own walk and run recordings. The preview aligns the phases of both silhouettes for side-by-side comparison.

The motion is adapted from Microsoft Rocketbox via the repository's converted clips. See [MOTION-LICENSE.txt](MOTION-LICENSE.txt).
