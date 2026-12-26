# Neutral washbasin decorative geometry

The existing pedestal was kept. The bowl uses a continuous 28-sided
profile from the outside apron through a rounded rim into the concave
ceramic interior, retaining a recognizable open cavity. The decorative
drain is a separate inset metal ring with a dark recessed center; its
lower ring intersects the ceramic floor rather than floating. The tap
is an independent, smoothly swept decorative arc with a supported lever.
It is not a plumbing, mechanical, hydraulic or structural model.

Physical reference proportions (not copied designs):
- [Kohler Wellworth K-2293-4 technical drawing](https://resources.kohler.com/plumbing/kohlerla/pdf/K-2293-4_spec.pdf).
- [Roca Fineceramic 550×460 basin](https://www.export.roca.com/products/wall-hung-fineceramic-basin-327741..0?sku=A327741620).

The existing 0.55 × 1.02 × 0.46 m catalog envelope remains; the art
model is 0.54784 × 1.01322 × 0.45819 m. The original top height was
1.03386 m. The new model fits the stated catalog envelope. The bowl's
ceramic floor is at 0.748 m and the rim at 0.862 m; there is no painted
shadow ramp inside the bowl. These are modeled dimensions, not a
manufacturer's measured wall thickness.

| Metric | Original | Candidate |
|---|---:|---:|
| Mesh triangles | 612 | 1192 |
| Mesh vertices | 438 | 769 |
| Existing catalogue budget | 1200 | 1200 |
| Native PHOTOREAL draw calls (studio) | 14 | 14 |
| Native submitted triangles (studio, includes shadow passes) | 1908 | 3648 |
| Native TOASTER draw calls (studio) | 7 | 7 |
| Native submitted triangles (studio) | 1272 | 2432 |

Two focused tests passed: deterministic, finite, nondegenerate bounded
mesh and a vertical ceramic surface check verifying the open bowl
center is recessed well below the rim. Numerical profile audit and
independent native render review exercised whole, macro, held-out and
TOASTER views. The final decorative ring was corrected to contact the
ceramic cap, then retested and rerendered. No textures, runtime systems,
shared material parameter or shared tap helper change.

The **current existing material remains** for compatibility with the
game's v0.1.9 pin. A separate optional dielectric glazed ceramic material
was tested in the native neutral witness using a complete shader override.
It reduced broad metallic-like reflections and avoided gritty polymer
appearance. Do not assign the new vertex material ID until a compatible
engine version is available. No GPU hardware performance, gameplay, or
photorealism claim. The fixture rendered using software Vulkan only.
