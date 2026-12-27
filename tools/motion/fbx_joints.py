"""Run by convert.py inside Blender: writes the joints of a Rocketbox animation (`Bip01`) to an .npz.

    blender --background --factory-startup --python tools/motion/fbx_joints.py -- IN.fbx OUT.npz
"""

import sys

import bpy
import numpy as np

SOURCE, OUT = sys.argv[sys.argv.index("--") + 1 :]
JOINTS = {"head": "Head", "neck": "Neck", "pelvis": "Pelvis"}
for s, side in (("l", "L"), ("r", "R")):
    JOINTS |= {f"hip_{s}": f"{side} Thigh", f"knee_{s}": f"{side} Calf", f"ankle_{s}": f"{side} Foot", f"ball_{s}": f"{side} Toe0"}
    JOINTS |= {f"shoulder_{s}": f"{side} UpperArm", f"elbow_{s}": f"{side} Forearm", f"wrist_{s}": f"{side} Hand"}

bpy.ops.object.select_all(action="SELECT")
bpy.ops.object.delete()
bpy.ops.import_scene.fbx(filepath=SOURCE)
rig = next(o for o in bpy.data.objects if o.type == "ARMATURE")
scene = bpy.context.scene
action = rig.animation_data.action
first, last = (int(round(v)) for v in action.frame_range)
bones = {}
for name, bone in JOINTS.items():
    found = [b.name for b in rig.pose.bones if b.name.lower().endswith(bone.lower())]
    bones[name] = min(found, key=len)
turn = np.array([[1.0, 0, 0], [0, 0, 1], [0, -1, 0]])  # Z up to Y up
data = {n: [] for n in bones} | {"turn_pelvis": [], "turn_head": []}
rest = {n: np.array(rig.matrix_world @ rig.data.bones[b].matrix_local) for n, b in bones.items()}
for f in range(first, last + 1):
    scene.frame_set(f)
    for n, b in bones.items():
        m = np.array(rig.matrix_world @ rig.pose.bones[b].matrix)
        data[n].append(turn @ m[:3, 3])
        if n in ("pelvis", "head"):
            r, r0 = (x[:3, :3] / np.linalg.norm(x[:3, :3], axis=0) for x in (m, rest[n]))
            data["turn_" + n].append(turn @ r @ r0.T @ turn.T)
out = {n: np.array(v) for n, v in data.items()} | {f"rest_{n}": turn @ m[:3, 3] for n, m in rest.items()}
np.savez(OUT, fps=scene.render.fps / scene.render.fps_base, **out)
print("joints:", last - first + 1, "frames at", scene.render.fps, bones)
