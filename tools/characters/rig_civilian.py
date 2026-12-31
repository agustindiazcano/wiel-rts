"""Skin the supplied civilian T-pose and bake its looping idle clip, preserving the PBR textures."""
import io
import json
import math
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

root = Path(__file__).resolve().parents[2]
source = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "3d-models/civilian/civilian.glb"
data = source.read_bytes()
size = struct.unpack_from("<I", data, 12)[0]
doc = json.loads(data[20:20 + size])
blob = bytearray(data[28 + size:])
prim = doc["meshes"][0]["primitives"][0]
attr = prim["attributes"]
pos = doc["accessors"][attr["POSITION"]]
offset = doc["bufferViews"][pos["bufferView"]].get("byteOffset", 0) + pos.get("byteOffset", 0)
xyz = np.frombuffer(blob, "<f4", pos["count"] * 3, offset).reshape(-1, 3).copy()
assert xyz.shape == (2489, 3) and len(doc["nodes"]) == 1


def add(values, shape, dtype="<f4", bounds=False):
    a = np.asarray(values, dtype=dtype)
    blob.extend(b"\0" * (-len(blob) % 4))
    view = dict(buffer=0, byteOffset=len(blob), byteLength=a.nbytes)
    doc["bufferViews"].append(view)
    blob.extend(a.tobytes())
    entry = dict(bufferView=len(doc["bufferViews"]) - 1, count=len(a), type=shape,
                 componentType=5121 if dtype == "u1" else 5126)
    if bounds:
        entry.update(min=[float(a.min())], max=[float(a.max())])
    doc["accessors"].append(entry)
    return len(doc["accessors"]) - 1


nodes = doc["nodes"]
nodes[0] = dict(name="Civilian", mesh=0, skin=0)
pivots = [np.zeros(3)]


def joint(name, parent, pivot):
    index = len(nodes)
    pivots.append(np.array(pivot))
    nodes.append(dict(name=name, translation=(pivots[index] - pivots[parent]).tolist()))
    if parent:
        nodes[parent].setdefault("children", []).append(index)
    return index


base = joint("Root", 0, (0, 0, 0))
chest = joint("Spine", base, (0, 0.03, 0))
head = joint("Head", chest, (0, 0.665, 0))
arms = {}
for side, name in [(-1, "Right"), (1, "Left")]:
    arm = joint(name + "UpperArm", chest, (0.181 * side, 0.535, -0.024))
    elbow = joint(name + "Forearm", arm, (0.498 * side, 0.505, -0.04))
    hand = joint(name + "Hand", elbow, (0.743 * side, 0.492, -0.047))
    arms[side] = arm, elbow, hand
doc["scenes"][0]["nodes"] = [0, 1]
inverse = np.tile(np.eye(4), (len(nodes) - 1, 1, 1))
inverse[:, 3, :3] = -np.array(pivots[1:])
doc["skins"] = [dict(skeleton=base, joints=list(range(1, len(nodes))),
                     inverseBindMatrices=add(inverse, "MAT4"))]


def ease(a, b, x):
    t = max(0, min(1, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


ids, weights = [], []
for x, y, z in xyz:
    arm, elbow, hand = arms[1 if x > 0 else -1]
    u = abs(x)
    if u > 0.14 and y > 0.38:
        shoulder = ease(0.14, 0.245, u) * ease(0.38, 0.445, y)
        bend = shoulder * ease(0.445, 0.555, u)
        wrist = bend * ease(0.72, 0.78, u)
        ids.append([chest, arm, elbow, hand])
        weights.append([1 - shoulder, shoulder - bend, bend - wrist, wrist])
    else:
        spine = ease(-0.11, 0.22, y)
        neck = ease(0.622, 0.717, y)
        ids.append([base, chest, head, base])
        weights.append([1 - spine, spine - neck, neck, 0])
assert np.min(weights) >= 0
attr["JOINTS_0"] = add(np.array(ids) - 1, "VEC4", "u1")
attr["WEIGHTS_0"] = add(weights, "VEC4")
clip = dict(name="Idle - look around", samplers=[], channels=[])
doc["animations"] = [clip]
times = np.linspace(0, 8, 161)
clock = add(times, "SCALAR", bounds=True)


def rotate(node, angles):
    quats = []
    for t in times:
        x, y, z = np.radians(angles(t * math.pi / 4)) / 2
        a, b, c = np.cos([x, y, z])
        i, j, k = np.sin([x, y, z])
        quats.append([i*b*c - a*j*k, a*j*c + i*b*k, a*b*k - i*j*c, a*b*c + i*j*k])
    clip["channels"].append(dict(sampler=len(clip["samplers"]), target=dict(node=node, path="rotation")))
    clip["samplers"].append(dict(input=clock, output=add(quats, "VEC4"), interpolation="LINEAR"))


sin = math.sin
rotate(chest, lambda t: (1.4*sin(2*t), 3.7*sin(t), 1.6*sin(t + 0.4)))
rotate(head, lambda t: (3*sin(2*t - 0.5), 17*sin(t) + 5*sin(3*t), -2*sin(t)))
for s, (arm, elbow, hand) in arms.items():
    rotate(arm, lambda t: (-4, -s*4, -s*(80 + 1.5*sin(2*t + s))))
    rotate(elbow, lambda t: (0, -s*(15 + 4*sin(2*t + 0.6*s)), s*2))
    rotate(hand, lambda t: (0, s*4, s*3*sin(2*t)))

# Convert all embedded textures to 1024x1024 PNG so wiel_engine's PNG-only PbrAssetData loader
# decodes baseColorTexture (which may be JPEG) and keeps VRAM / binary size compact.
for im in doc.get("images", []):
    bv = doc["bufferViews"][im["bufferView"]]
    off = bv.get("byteOffset", 0)
    raw = bytes(blob[off:off + bv["byteLength"]])
    img = Image.open(io.BytesIO(raw))
    if max(img.size) > 1024:
        img = img.resize((1024, 1024), Image.LANCZOS)
    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    png_bytes = buf.getvalue()
    blob.extend(b"\0" * (-len(blob) % 4))
    bv["byteOffset"] = len(blob)
    bv["byteLength"] = len(png_bytes)
    blob.extend(png_bytes)
    im["mimeType"] = "image/png"

# Repack bufferViews tightly so the old oversized image bytes are dropped.
packed = bytearray()
for bv in doc["bufferViews"]:
    off = bv.get("byteOffset", 0)
    chunk = blob[off:off + bv["byteLength"]]
    packed.extend(b"\0" * (-len(packed) % 4))
    bv["byteOffset"] = len(packed)
    packed.extend(chunk)
blob = packed

doc["buffers"][0]["byteLength"] = len(blob)
meta = json.dumps(doc, separators=(",", ":")).encode()
meta += b" " * (-len(meta) % 4)
out = root / "assets/characters/civilian.glb"
out.write_bytes(struct.pack("<4sIIII", b"glTF", 2, 28 + len(meta) + len(blob), len(meta), 0x4E4F534A)
                + meta + struct.pack("<II", len(blob), 0x004E4942) + blob)
print(out)

