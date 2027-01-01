"""Skin the two source civilians and retarget the repository's Rocketbox loops."""
import argparse
import io
import json
from pathlib import Path
import struct
import sys

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/motion"))
import skeleton as sk

IDENTITY = np.array([0.0, 0.0, 0.0, 1.0])
UP = np.array([0.0, 1.0, 0.0])
FRONT = np.array([0.0, 0.0, 1.0])

# Positive-X landmarks in glTF coordinates. The opposite side is mirrored.
LANDMARKS = {
    "civilian": dict(
        hips=(0, 0.001, -0.011), spine=(0, 0.195, -0.013), head=(0, 0.674, 0.009),
        shoulder=(0.189, 0.543, -0.026), elbow=(0.502, 0.506, -0.04),
        wrist=(0.743, 0.492, -0.047), fingers=(0.898, 0.487, -0.045),
        hip=(0.105, -0.004, -0.014), knee=(0.125, -0.437, 0.003),
        ankle=(0.132, -0.850, -0.032),
    ),
    "civilian-female": dict(
        hips=(0, 0.067, -0.013), spine=(0, 0.25, 0.014), head=(0, 0.663, -0.005),
        shoulder=(0.157, 0.569, -0.039), elbow=(0.294, 0.299, -0.041),
        wrist=(0.413, 0.058, -0.017), fingers=(0.481, -0.073, -0.017),
        hip=(0.111, 0.064, -0.027), knee=(0.139, -0.409, -0.014),
        ankle=(0.163, -0.836, -0.038),
    ),
}


def ramp(start, end, value):
    fraction = np.clip((value - start) / (end - start), 0, 1)
    return fraction**2 * (3 - 2 * fraction)


def project(points, start, end):
    direction = end - start
    return (points - start) @ direction / (direction @ direction)


class Glb:
    def __init__(self, path):
        data = path.read_bytes()
        magic, version, size, json_size, kind = struct.unpack_from("<4s4I", data)
        if (magic, version, size, kind) != (b"glTF", 2, len(data), 0x4E4F534A):
            raise ValueError(f"Invalid GLB: {path}")
        self.doc = json.loads(data[20:20 + json_size])
        self.buffer = bytearray(data[28 + json_size:])

    def positions(self, primitive):
        accessor = self.doc["accessors"][primitive["attributes"]["POSITION"]]
        view = self.doc["bufferViews"][accessor["bufferView"]]
        if accessor["componentType"] != 5126 or "sparse" in accessor:
            raise ValueError("Expected float32 positions")
        return np.ndarray(
            (accessor["count"], 3), "<f4", self.buffer,
            view.get("byteOffset", 0) + accessor.get("byteOffset", 0),
            (view.get("byteStride", 12), 4),
        ).astype(float)

    def accessor(self, values, shape, dtype="<f4", bounds=False):
        array = np.asarray(values, dtype=dtype)
        self.buffer.extend(bytes(-len(self.buffer) % 4))
        view = dict(buffer=0, byteOffset=len(self.buffer), byteLength=array.nbytes)
        self.buffer.extend(array.tobytes())
        views, accessors = self.doc["bufferViews"], self.doc["accessors"]
        accessors.append(dict(
            bufferView=len(views), type=shape, count=len(array),
            componentType=5121 if dtype == "u1" else 5126,
        ))
        views.append(view)
        if bounds:
            accessors[-1].update(min=[float(array.min())], max=[float(array.max())])
        return len(accessors) - 1

    def write(self, path):
        self.buffer.extend(bytes(-len(self.buffer) % 4))
        self.doc["buffers"][0]["byteLength"] = len(self.buffer)
        meta = json.dumps(self.doc, separators=(",", ":")).encode()
        meta += b" " * (-len(meta) % 4)
        path.write_bytes(
            struct.pack("<4s4I", b"glTF", 2, 28 + len(meta) + len(self.buffer),
                        len(meta), 0x4E4F534A)
            + meta + struct.pack("<2I", len(self.buffer), 0x004E4942) + self.buffer
        )

    def prepare_game_textures(self):
        from PIL import Image

        views = self.doc["bufferViews"]
        images = {image["bufferView"]: image for image in self.doc.get("images", [])}
        packed = bytearray()
        for index, view in enumerate(views):
            offset = view.get("byteOffset", 0)
            content = self.buffer[offset:offset + view["byteLength"]]
            if index in images:
                with Image.open(io.BytesIO(content)) as texture:
                    texture.load()
                    texture.thumbnail((1024, 1024), Image.Resampling.LANCZOS)
                    encoded = io.BytesIO()
                    texture.save(encoded, format="PNG", optimize=True)
                    content = encoded.getvalue()
                images[index]["mimeType"] = "image/png"
            packed.extend(bytes(-len(packed) % 4))
            view.update(byteOffset=len(packed), byteLength=len(content))
            packed.extend(content)
        self.buffer = packed


class Rig:
    def __init__(self, landmarks):
        self.points = {key: np.array(point) for key, point in landmarks.items()}
        p = self.points
        self.bones = []
        self.hips = self.add("Hips", None, p["hips"], sk.HIPS)
        self.spine = self.add("Spine", self.hips, p["spine"], sk.BODY)
        self.head = self.add("Head", self.spine, p["head"], sk.HEAD)
        self.limbs = []
        for side, suffix, mocap in [
            (1, ".L", (sk.LU, sk.LH, sk.LF, sk.LT, sk.LS, sk.LO)),
            (-1, ".R", (sk.RU, sk.RH, sk.RF, sk.RT, sk.RS, sk.RO)),
        ]:
            shoulder, elbow, wrist, fingers, hip, knee, ankle = (
                p[key] * [side, 1, 1]
                for key in ("shoulder", "elbow", "wrist", "fingers", "hip", "knee", "ankle")
            )
            arm_axis = sk.limb(elbow - shoulder, -FRONT)
            upper = self.add("UpperArm" + suffix, self.spine, shoulder, mocap[0], arm_axis)
            hinge = sk.limb(wrist - elbow, np.cross(sk.qrot(arm_axis, [1, 0, 0]), elbow - wrist))
            fore = self.add("Forearm" + suffix, upper, elbow, mocap[1], hinge)
            hand = self.add("Hand" + suffix, fore, wrist, mocap[2], sk.limb(fingers - wrist, -UP))
            thigh = self.add("Thigh" + suffix, self.hips, hip, mocap[3], sk.limb(knee - hip, FRONT))
            shin = self.add("Shin" + suffix, thigh, knee, mocap[4], sk.limb(ankle - knee, FRONT))
            foot = self.add("Foot" + suffix, shin, ankle, mocap[5])
            self.limbs.append((side, upper, fore, hand, thigh, shin, foot))

    def add(self, name, parent, pivot, source, rest_axis=IDENTITY):
        self.bones.append((name, parent, pivot, source, rest_axis))
        return len(self.bones) - 1

    def bind(self, glb, floor):
        nodes = glb.doc["nodes"]
        if len(nodes) != 1 or nodes[0].get("mesh") != 0 or glb.doc.get("skins"):
            raise ValueError("Expected a single unskinned civilian mesh node")
        if "matrix" in nodes[0] and not np.allclose(nodes[0]["matrix"], np.eye(4).ravel()):
            raise ValueError("Expected source mesh with an identity transform")
        nodes[0].update(name="Civilian mesh", skin=0, translation=[0, -floor, 0])
        nodes[0].pop("matrix", None)
        matrices = np.tile(np.eye(4), (len(self.bones), 1, 1))
        for index, (name, parent, pivot, _, _) in enumerate(self.bones):
            origin = pivot - self.bones[parent][2] if parent is not None else pivot - UP * floor
            nodes.append(dict(name=name, translation=origin.tolist()))
            matrices[index, 3, :3] = -pivot
            if parent is not None:
                nodes[parent + 1].setdefault("children", []).append(index + 1)
        glb.doc["scenes"][0]["nodes"] = [0, self.hips + 1]
        glb.doc["skins"] = [dict(
            name="Civilian rig", skeleton=self.hips + 1, joints=list(range(1, len(nodes))),
            inverseBindMatrices=glb.accessor(matrices, "MAT4"),
        )]

    def skin(self, points, female):
        x, y, _ = points.T
        outward = np.abs(x)
        weights = np.zeros((len(points), len(self.bones)))
        arms = np.zeros(len(points))
        legs = np.zeros(len(points))
        for side, upper, fore, hand, thigh, shin, foot in self.limbs:
            shoulder, elbow, wrist, hip, knee, ankle = (
                self.bones[index][2] for index in (upper, fore, hand, thigh, shin, foot)
            )
            if female:
                boundary = np.interp(y, [-0.16, 0.12, 0.30, 0.45, 0.56, 0.66],
                                     [0.35, 0.285, 0.212, 0.147, 0.127, 0.14])
                arm = ramp(-0.015, 0.050, outward - boundary) * ramp(0.66, 0.59, y)
            else:
                arm = ramp(0.135, 0.25, outward) * ramp(0.36, 0.465, y)
            arm *= x * side > 0
            forearm = arm * ramp(0.80, 1.15, project(points, shoulder, elbow))
            palm = forearm * ramp(0.86, 1.13, project(points, elbow, wrist))
            weights[:, upper], weights[:, fore], weights[:, hand] = arm - forearm, forearm - palm, palm
            arms += arm

            right_or_left = ramp(-0.047, 0.047, x * side)
            leg = (1 - arm) * ramp(hip[1] + 0.105, hip[1] - 0.18, y) * right_or_left
            lower = leg * ramp(0.85, 1.14, project(points, hip, knee))
            shoe = lower * ramp(0.86, 1.05, project(points, knee, ankle))
            weights[:, thigh], weights[:, shin], weights[:, foot] = leg - lower, lower - shoe, shoe
            legs += leg

        torso = 1 - arms - legs
        spine = torso * ramp(self.points["spine"][1] - 0.12, self.points["spine"][1] + 0.17, y)
        head = spine * ramp(0.613, 0.714, y)
        weights[:, self.hips], weights[:, self.spine], weights[:, self.head] = torso - spine, spine - head, head
        joints = np.argsort(-weights, axis=1, kind="stable")[:, :4]
        strongest = np.maximum(0, np.take_along_axis(weights, joints, axis=1))
        strongest /= strongest.sum(axis=1, keepdims=True)
        return joints, strongest

    def animation(self, glb, clip_name, motion, ground, floor, female):
        clip = sk.read_clip(ROOT / "assets/motion" / (motion + ".clip"))
        xyz, joints, weights = ground
        source = clip["rot"]
        positions, rotations, local = [], [], []
        hips = clip["hips"].copy()
        hips -= np.median(hips, axis=0)
        # The source uses narrower hips and a slightly shorter reference skeleton.
        hips[:, 0] *= 1.1
        hips += self.points["hips"] - UP * floor
        for name, parent, pivot, bone, axis in self.bones:
            rotation = sk.qmul(source[:, bone], sk.qconj(axis))
            if name == "Head" and female and clip_name == "Idle":
                phase = np.linspace(0, 2 * np.pi, len(source))
                rotation = sk.qmul(rotation, sk.qaxis([0, 1, 0], 0.13 * np.sin(phase)))
            if parent is None:
                positions.append(hips)
                local.append(rotation)
            else:
                positions.append(positions[parent] + sk.qrot(rotations[parent], pivot - self.bones[parent][2]))
                local.append(sk.qmul(sk.qconj(rotations[parent]), rotation))
            rotations.append(rotation)

        # Match the original aerial phase while fitting the actual boot soles to ground level.
        source_floor = sk.soles(sk.forward(clip["hips"], source), source)[..., 1].min(axis=(1, 2))
        air = np.maximum(0, source_floor)
        bind = np.array([bone[2] for bone in self.bones])
        for frame in range(len(hips)):
            posed = sk.qrot(np.array(rotations)[:, frame][joints], xyz[:, None] - bind[joints])
            posed += np.array(positions)[:, frame][joints]
            sole = (posed[:, :, 1] * weights).sum(axis=1)
            hips[frame, 1] += air[frame] - sole.min()

        channels, samplers = [], []
        times = glb.accessor(np.arange(len(hips)) / clip["fps"], "SCALAR", bounds=True)

        def channel(node, path, values, shape):
            values[-1] = values[0]
            channels.append(dict(sampler=len(samplers), target=dict(node=node + 1, path=path)))
            samplers.append(dict(input=times, output=glb.accessor(values, shape), interpolation="LINEAR"))

        channel(self.hips, "translation", hips, "VEC3")
        for index, rotation in enumerate(local):
            channel(index, "rotation", sk.smooth_signs(rotation), "VEC4")
        extras = {"loop": True, "inPlace": True, "sourceClip": motion,
                  "nominalSpeed": clip["distance"] * clip["fps"] / (len(hips) - 1)}
        return dict(name=clip_name, channels=channels, samplers=samplers, extras=extras)


def rig_civilian(source, destination, game_assets=False):
    female = source.stem == "civilian-female"
    rig = Rig(LANDMARKS[source.stem])
    glb = Glb(source)
    primitives = glb.doc["meshes"][0]["primitives"]
    points = [glb.positions(primitive) for primitive in primitives]
    floor = min(p[:, 1].min() for p in points)
    rig.bind(glb, floor)
    boots = []
    for primitive, xyz in zip(primitives, points):
        joints, weights = rig.skin(xyz, female)
        attributes = primitive["attributes"]
        attributes["JOINTS_0"] = glb.accessor(joints, "VEC4", "u1")
        attributes["WEIGHTS_0"] = glb.accessor(weights, "VEC4")
        boot = xyz[:, 1] < floor + 0.075
        boots.append((xyz[boot], joints[boot], weights[boot]))
    ground = tuple(np.concatenate(channel) for channel in zip(*boots))
    motions = ("man_idle", "woman_walk", "woman_run") if female else ("man_idle", "man_walk", "man_run")
    glb.doc["animations"] = [
        rig.animation(glb, name, motion, ground, floor, female)
        for name, motion in zip(("Idle", "Walk", "Run"), motions)
    ]
    if game_assets:
        glb.prepare_game_textures()
    glb.write(destination)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source_dir", type=Path)
    parser.add_argument("output_dir", type=Path)
    parser.add_argument("--game-assets", action="store_true",
                        help="write game asset names with embedded PNG textures up to 1024 pixels")
    args = parser.parse_args()
    args.output_dir.mkdir(parents=True, exist_ok=True)
    for name in LANDMARKS:
        out = args.output_dir / (name + (".glb" if args.game_assets else "-rigged.glb"))
        rig_civilian(args.source_dir / (name + ".glb"), out, args.game_assets)
        print(out)


if __name__ == "__main__":
    main()
