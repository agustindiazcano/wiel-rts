"""Pieces shared by the models of this folder. Runs inside Blender:

    blender -b --factory-startup -P tools/blender-lab/ak47.py -- OUTPUT_FOLDER

Everything is built with the axes of the engine: meters, +Y up, +Z ahead, the left side at +X.
"""

import json
import math
import struct
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

V = Vector


def start():
    """Empties the scene and returns the folder to write to."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    out = Path(sys.argv[sys.argv.index("--") + 1])
    out.mkdir(parents=True, exist_ok=True)
    return out


def outward(bm):
    """Every face looks outside. Blender alone sometimes leaves a whole closed mesh inside out."""
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if all(len(e.link_faces) == 2 for e in bm.edges) and bm.calc_volume(signed=True) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)


class Piece:
    """A mesh with one material. `paint(position, normal)` gives linear RGB; `color` is the plain one."""

    def __init__(self, bm, color=(0.5, 0.5, 0.5), mat="plain", node="Model", part=0, paint=None, smooth=35, ao=1.0):
        self.bm, self.color, self.mat, self.node, self.part, self.paint, self.smooth, self.ao = bm, color, mat, node, part, paint, smooth, ao

    def move(self, *m):
        for x in m:
            self.bm.transform(x if isinstance(x, Matrix) else Matrix.Translation(V(x)))
        return self

    def copy(self):
        return Piece(self.bm.copy(), self.color, self.mat, self.node, self.part, self.paint, self.smooth, self.ao)

    def mirror(self):
        """The same piece on the other side of x = 0."""
        p = self.copy()
        p.bm.transform(Matrix.Scale(-1, 4, V((1, 0, 0))))
        bmesh.ops.reverse_faces(p.bm, faces=p.bm.faces)
        return p


def rot(axis, degrees):
    return Matrix.Rotation(math.radians(degrees), 4, {"x": V((1, 0, 0)), "y": V((0, 1, 0)), "z": V((0, 0, 1))}.get(axis, axis))


def modify(bm, kind, **settings):
    """Runs one modifier of Blender over a mesh."""
    mesh = bpy.data.meshes.new("tmp")
    bm.to_mesh(mesh)
    bm.free()
    ob = bpy.data.objects.new("tmp", mesh)
    bpy.context.collection.objects.link(ob)
    mod = ob.modifiers.new("m", kind)
    for k, v in settings.items():
        setattr(mod, k, v)
    bpy.context.view_layer.update()
    done = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    out = bmesh.new()
    out.from_mesh(done)
    bpy.data.objects.remove(ob)
    bpy.data.meshes.remove(mesh)
    bpy.data.meshes.remove(done)
    return out


def weighted(mesh):
    """Large faces decide the normals, so that a bevel does not shade the flat sides."""
    ob = bpy.data.objects.new("w", mesh)
    bpy.context.collection.objects.link(ob)
    mod = ob.modifiers.new("w", "WEIGHTED_NORMAL")
    mod.keep_sharp = True
    bpy.context.view_layer.update()
    out = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(ob)
    return out


def dice(bm, step, axes="xyz"):
    """Cuts a mesh every `step` meters, to have vertices where the paint changes."""
    for axis in axes:
        k = "xyz".index(axis)
        lo, hi = min(v.co[k] for v in bm.verts), max(v.co[k] for v in bm.verts)
        for i in range(1, int((hi - lo) / step) + 1):
            at, n = V((0, 0, 0)), V((0, 0, 0))
            at[k], n[k] = lo + i * step, 1
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], dist=1e-6, plane_co=at, plane_no=n)
    return bm


def bevel(bm, width, segments=2, angle=30):
    return modify(bm, "BEVEL", width=width, segments=segments, limit_method="ANGLE", angle_limit=math.radians(angle), use_clamp_overlap=True, harden_normals=False)


def boolean(bm, tool, how="DIFFERENCE", solver="EXACT"):
    mesh = bpy.data.meshes.new("tool")
    tool.to_mesh(mesh)
    tool.free()
    ob = bpy.data.objects.new("tool", mesh)
    bpy.context.collection.objects.link(ob)
    out = modify(bm, "BOOLEAN", object=ob, operation=how, solver=solver)
    bpy.data.objects.remove(ob)
    bpy.data.meshes.remove(mesh)
    return out


def slab(points, half, round_=0.0, segments=2, x=0.0):
    """Side view `points` (z, y) with a thickness of `half` to each side of `x`."""
    bm = bmesh.new()
    face = bm.faces.new([bm.verts.new((x - half, y, z)) for z, y in points])
    up = bmesh.ops.extrude_face_region(bm, geom=[face])
    bmesh.ops.translate(bm, verts=[g for g in up["geom"] if isinstance(g, bmesh.types.BMVert)], vec=(2 * half, 0, 0))
    outward(bm)
    return bevel(bm, round_, segments) if round_ else bm


def box(size, at=(0, 0, 0), round_=0.0, segments=2):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bm.transform(Matrix.Translation(V(at)) @ Matrix.Diagonal((*size, 1)))
    return bevel(bm, round_, segments) if round_ else bm


def lathe(profile, a, b, sides=20, caps=True):
    """Turns `profile` [(distance along a-b, radius)] around the line from `a` to `b`."""
    a, b = V(a), V(b)
    q = (b - a).to_track_quat("Z", "Y").to_matrix().to_4x4()
    bm = bmesh.new()
    rings = [[bm.verts.new((r * math.cos(t), r * math.sin(t), d)) for t in (math.tau * k / sides for k in range(sides))] for d, r in profile]
    for p, n in zip(rings, rings[1:]):
        for k in range(sides):
            bm.faces.new((p[k], p[(k + 1) % sides], n[(k + 1) % sides], n[k]))
    if caps:
        bm.faces.new(rings[0][::-1])
        bm.faces.new(rings[-1])
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bm.transform(Matrix.Translation(a) @ q)
    outward(bm)
    return bm


def rod(a, b, r, sides=16, r2=None):
    return lathe([(0, r), ((V(b) - V(a)).length, r if r2 is None else r2)], a, b, sides)


def tube(path, r, sides=8, flat=1.0):
    """A wire along `path`. `flat` squeezes it sideways, for straps."""
    pts = [V(p) for p in path]
    bm = bmesh.new()
    rings, side = [], None
    for i, p in enumerate(pts):
        along = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        side = (along.orthogonal() if side is None else side - along * side.dot(along)).normalized()
        up = along.cross(side)
        rings.append([bm.verts.new(p + (side * math.cos(t) + up * math.sin(t) * flat) * r) for t in (math.tau * k / sides for k in range(sides))])
    for p, n in zip(rings, rings[1:]):
        for k in range(sides):
            bm.faces.new((p[k], p[(k + 1) % sides], n[(k + 1) % sides], n[k]))
    bm.faces.new(rings[0][::-1])
    bm.faces.new(rings[-1])
    outward(bm)
    return bm


def join(*parts):
    out = bmesh.new()
    for bm in parts:
        mesh = bpy.data.meshes.new("j")
        bm.to_mesh(mesh)
        out.from_mesh(mesh)
        bpy.data.meshes.remove(mesh)
    return out


def noise(p, scale=1.0, octaves=3):
    """Fractal noise of Blender, about -1 to 1."""
    from mathutils import noise as n

    return n.fractal(V(p) * scale, 1.0, 2.0, octaves, noise_basis="PERLIN_ORIGINAL")


def srgb(hex_):
    """Linear RGB of a color such as 0x8A4B2A."""
    c = [(hex_ >> s & 255) / 255 for s in (16, 8, 0)]
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c)


def mix(a, b, k):
    k = max(0.0, min(1.0, k))
    return tuple(x + (y - x) * k for x, y in zip(a, b))


def rays(count=40):
    out = []
    for i in range(count):
        z = 1 - (i + 0.5) / count
        r, a = math.sqrt(1 - z * z), i * 2.39996
        out.append((V((r * math.cos(a), r * math.sin(a), z)), z))
    return out


def gathered(pieces):
    """Joins the pieces that share node, material and edges: Blender takes as long for one as for a thousand."""
    groups = {}
    for p in pieces:
        bmesh.ops.triangulate(p.bm, faces=p.bm.faces)
        groups.setdefault((p.node, p.part, p.mat, p.smooth, p.ao), []).append(p)
    out = []
    for (node, part, mat, smooth, ao), some in groups.items():
        whole, tones = bmesh.new(), []
        for p in some:
            mesh = bpy.data.meshes.new("g")
            p.bm.to_mesh(mesh)
            whole.from_mesh(mesh)
            tones += [p.paint or p.color] * len(mesh.polygons)
            bpy.data.meshes.remove(mesh)
        q = Piece(whole, mat=mat, node=node, part=part, smooth=smooth, ao=ao)
        q.tones = tones
        out.append(q)
    return out


def write(path, pieces, pivots=None, reach=0.3, dark=0.35, floor=None, count=40):
    """Bakes the shade of the corners in the vertices and writes the `.glb` that the engine reads.

    `pivots[(node, part)]` is the joint of a part: its vertices are stored from there, and the
    node is placed there for the viewers."""
    pivots = pivots or {}
    baked, soup, tris = [], [], []
    for p in pieces:
        bmesh.ops.triangulate(p.bm, faces=p.bm.faces)
        mesh = bpy.data.meshes.new("out")
        p.bm.to_mesh(mesh)
        mesh.shade_smooth()
        mesh.set_sharp_from_angle(angle=math.radians(p.smooth))
        mesh = weighted(mesh)
        first = len(soup)
        soup += [v.co.copy() for v in mesh.vertices]
        tris += [tuple(first + i for i in t.vertices) for t in mesh.polygons]
        baked.append((p, mesh))
    if floor is not None:
        n = len(soup)
        soup += [V((x, floor, z)) for x, z in ((-50, -50), (50, -50), (50, 50), (-50, 50))]
        tris += [(n, n + 2, n + 1), (n, n + 3, n + 2)]
    tree, fan = BVHTree.FromPolygons(soup, tris), rays(count)
    groups = {}
    for p, mesh in baked:
        pos, nor, col, idx, seen = groups.setdefault((p.node, p.part), {}).setdefault(p.mat, ([], [], [], [], {}))
        seen.clear()
        base = V(pivots.get((p.node, p.part), (0, 0, 0)))
        shade = {}
        tones = getattr(p, "tones", None)
        for t in mesh.polygons:
            tone = tones[t.index] if tones else p.paint or p.color
            for li in t.loop_indices:
                v, n = mesh.loops[li].vertex_index, mesh.corner_normals[li].vector
                key = (v, *(round(c * 50) for c in n))
                if key not in seen:
                    at = mesh.vertices[v].co
                    if key not in shade:
                        open_, total = 0.0, 0.0
                        q = n.to_track_quat("Z", "Y")
                        for d, w in fan:
                            hit = tree.ray_cast(at + n * reach * 0.006, q @ d, reach)[3]
                            total += w
                            open_ += w * (1.0 if hit is None else 0.75 * min(1.0, hit / reach))
                        shade[key] = 1 - (1 - open_ / total) * (1 - dark) * p.ao
                    c = tone(at, n) if callable(tone) else tone
                    seen[key] = len(pos)
                    pos.append(tuple(at - base))
                    nor.append(tuple(n))
                    col.append(tuple(max(0.0, min(1.0, x * shade[key])) for x in c))
                idx.append(seen[key])
    save_glb(path, groups, pivots)
    count = sum(len(g[3]) // 3 for m in groups.values() for g in m.values())
    print(f"[lab] {Path(path).name}: {count} triangles, {len(groups)} nodes")


def save_glb(path, groups, pivots):
    blob, views, acc, mats, meshes, nodes = bytearray(), [], [], [], [], []

    def add(a, kind, comp, target, **extra):
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": a.nbytes, "target": target})
        blob.extend(a.tobytes())
        acc.append({"bufferView": len(views) - 1, "componentType": comp, "count": len(a) if a.ndim > 1 else a.size, "type": kind, **extra})
        return len(acc) - 1

    # What the materials of glTF names of the engine cannot say travels as a part number
    special = {"glow": 101, "glass": 102, "chrome": 103, "rubber": 104, "gloss": 105, "marble": 105}
    split = {}
    for (node, part), by_mat in groups.items():
        for mat, data in by_mat.items():
            name = f"{node}{part}" if any(n == node and q for n, q in groups) else node
            mark = special.get(mat.partition(".")[2])
            split.setdefault((f"{name}.part{mark}" if mark else name, node, part), {})[mat] = data
    for (name, node, part), by_mat in split.items():
        prims = []
        for mat, (pos, nor, col, idx, _) in by_mat.items():
            if mat not in mats:
                mats.append(mat)
            p = np.array(pos, "<f4")
            rgba = np.full((len(col), 4), 255, "<u1")
            rgba[:, :3] = np.round(np.array(col) * 255)
            prims.append({
                "attributes": {
                    "POSITION": add(p, "VEC3", 5126, 34962, min=p.min(0).tolist(), max=p.max(0).tolist()),
                    "NORMAL": add(np.array(nor, "<f4"), "VEC3", 5126, 34962),
                    "COLOR_0": add(rgba, "VEC4", 5121, 34962, normalized=True),
                },
                "indices": add(np.array(idx, "<u4"), "SCALAR", 5125, 34963),
                "material": mats.index(mat),
            })
        meshes.append({"primitives": prims})
        nodes.append({"name": name, "mesh": len(meshes) - 1, "translation": list(map(float, pivots.get((node, part), (0, 0, 0))))})
    while len(blob) % 4:
        blob.append(0)
    doc = {
        "asset": {"version": "2.0", "generator": "wiel-rts tools/blender-lab"},
        "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}], "nodes": nodes, "meshes": meshes,
        "materials": [{"name": m} for m in mats], "accessors": acc, "bufferViews": views, "buffers": [{"byteLength": len(blob)}],
    }
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    Path(path).write_bytes(struct.pack("<4s2I", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob))
