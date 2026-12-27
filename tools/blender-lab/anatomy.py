"""Takes the heads out of the "Human Base Meshes" of Blender Studio (CC0), in the axes of the game and
with their eyes where the skeleton wants them. Only needed to make `anatomy/*.npz` again.

    blender -b --factory-startup -P tools/blender-lab/anatomy.py -- human_base_meshes_bundle.blend"""

import sys
from pathlib import Path

import bpy
import numpy as np

bpy.ops.wm.open_mainfile(filepath=sys.argv[-1], use_scripts=False)
for who in ("male", "female"):
    o = bpy.data.objects[f"GEO-body_{who}_realistic"]
    if o.name not in bpy.context.scene.collection.objects:
        bpy.context.scene.collection.objects.link(o)
    m = o.modifiers[0]
    m.levels = m.render_levels = 2
    o.hide_viewport = False
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    me.calc_loop_triangles()
    v, t = np.empty(len(me.vertices) * 3, np.float32), np.empty(len(me.loop_triangles) * 3, np.int32)
    me.vertices.foreach_get("co", v)
    me.loop_triangles.foreach_get("vertices", t)
    turn = lambda p: np.stack([p[..., 0], p[..., 2], -p[..., 1]], -1).astype(np.float32)
    v, t = turn(v.reshape(-1, 3)), t.reshape(-1, 3)
    eyes = []
    for side in "LR":
        e = bpy.data.objects[f"GEO-body_{who}_realistic.eye.{side}"]
        a = np.array([o.matrix_world.inverted() @ e.matrix_world @ x.co for x in e.data.vertices])
        eyes.append((a.min(0) + a.max(0)) / 2)
    eyes = turn(np.array(eyes))
    # The eyes at the origin; the neck is cut before the shoulders
    at = eyes.mean(0) * (0, 1, 1)
    v, eyes = v - at, eyes - at
    keep = (v[:, 1] > -0.185) & (np.hypot(v[:, 0], v[:, 2] + 0.075) < np.where(v[:, 1] > -0.12, 9, 0.090))
    t = t[keep[t].all(1)]
    used = np.unique(t)
    new = np.full(len(v), -1)
    new[used] = np.arange(len(used))
    np.savez_compressed(Path(__file__).parent / "anatomy" / f"{who}_head.npz", v=v[used].astype(np.float32), t=new[t].astype(np.int32), eyes=eyes.astype(np.float32))
    print("[lab]", who, len(used), "vertices", v[used].min(0), v[used].max(0), eyes)
