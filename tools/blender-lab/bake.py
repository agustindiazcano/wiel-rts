"""Turns pieces of clay into a textured character of the engine: `<name>.chr` and `<name>.tex`.

The low mesh is unwrapped by Blender. Each texel looks for its point of the fine shape (the function
it was made from), and asks it for its color, roughness and normal. The layouts are those of
`characters.rs` in the engine; `tools/characters/convert.py` writes the same ones.

etcpak is needed:  <Blender>/python/bin/python -m pip install --target target/pylibs etcpak"""

import math
import struct
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).parents[2] / "target" / "pylibs"))
import etcpak

from lab import V, Matrix, rays

BODY, HEAD, HIPS, RU, RFU, RF, LU, LFU, LF, LT, LS, RT, RS = range(13)
UPPER_ARM, FOREARM, THIGH, SHIN, BOOT = 0.29, 0.26, 0.42, 0.41, 0.09
HIP = THIGH + SHIN + BOOT
LODS = (1.0, 0.35, 0.10)
MOST = 29_800  # the engine takes 30,000 triangles


class Skin:
    """A piece of a character. `look(points, normals, local)` gives color (linear) and roughness;
    `relief(points, local)` a height in meters; `shape` is the function the mesh comes from."""

    def __init__(self, bm, look, rig, layer=1, shape=None, relief=None, m=None, dense=1.0, smooth=60, ao=1.0, fine=None):
        self.bm, self.look, self.rig, self.layer, self.shape, self.relief, self.dense, self.smooth, self.ao = bm, look, rig, layer, shape, relief, dense, smooth, ao
        self.fine = fine  # a `Fine`: the dense mesh that `bm` is the simple version of
        self.m = m or Matrix.Identity(4)
        if m is not None:
            bm.transform(m)
        self.inv = np.array(self.m.inverted(), np.float32)

    def local(self, p):
        return p @ self.inv[:3, :3].T + self.inv[:3, 3]


def step(x, a, b):
    k = np.clip((x - a) / (b - a), 0, 1)
    return k * k * (3 - 2 * k)


def frames(shoulder, neck):
    """T-pose of the engine: same as `bind_pose` of tools/characters/convert.py."""

    def limb_(o, d, face):
        y = -V(d).normalized()
        z = (V(face) - y * V(face).dot(y)).normalized()
        return Matrix.Translation(V(o)) @ Matrix((y.cross(z), y, z)).transposed().to_4x4()

    hips = Matrix.Translation(V((0, HIP, 0)))
    out = [None] * 13
    out[BODY] = out[HIPS] = hips
    out[HEAD] = hips @ Matrix.Translation(V(neck))
    pole = (0, 0.86, -0.50)
    for s, (u, fu, f, t, sh) in ((-1, (RU, RFU, RF, RT, RS)), (1, (LU, LFU, LF, LT, LS))):
        at = V((0, HIP, 0)) + V((shoulder[0] * s, shoulder[1], shoulder[2]))
        d = V((s, 0, 0))
        out[u], out[fu], out[f] = limb_(at, d, pole), limb_(at + d * UPPER_ARM, d, pole), limb_(at + d * UPPER_ARM, d, (0, -1, 0))
        out[t] = hips @ Matrix.Rotation(s * 0.10, 4, "Y") @ Matrix.Translation(V((s * 0.098, 0, 0))) @ Matrix.Rotation(s * 0.045, 4, "Z")
        out[sh] = out[t] @ Matrix.Translation(V((0, -THIGH, 0)))
    return out


def weights(p, rig, shoulder, neck):
    """How much each point follows each bone, by the place of the joints in the T-pose."""
    w = np.zeros((len(p), 13), np.float32)
    x, y = np.abs(p[:, 0]), p[:, 1]
    left = p[:, 0] > 0
    elbow = UPPER_ARM + shoulder[0]
    high, up_neck = y + 0.53293 - shoulder[1], y + 0.65876 - neck[1]  # the limits below are those of the marine

    def side(bone_left, bone_right, k):
        w[:, bone_left] += np.where(left, k, 0)
        w[:, bone_right] += np.where(left, 0, k)

    def arm(k):
        hinge = np.clip(1 - np.abs(x - elbow) / 0.06, 0, 1)
        side(LFU, RFU, k * hinge)
        side(LU, RU, np.where(x < elbow, k * (1 - hinge), 0))
        side(LF, RF, np.where(x < elbow, 0, k * (1 - hinge)))

    if rig in ("body", "head", "hips"):
        w[:, {"body": BODY, "head": HEAD, "hips": HIPS}[rig]] = 1
    elif rig == "neck":
        k = step(up_neck, 1.545, 1.60)
        w[:, HEAD], w[:, BODY] = k, 1 - k
    elif rig == "jacket":
        a = step(x + 0.21037 - shoulder[0], 0.150, 0.250) * step(high, 1.285, 1.375)
        arm(a)
        up = step(y, 0.955, 1.10)
        skirt = 0.45 * step(-y, -0.955, -0.885)
        w[:, BODY] += (1 - a) * up
        w[:, HIPS] += (1 - a) * (1 - up) * (1 - skirt)
        share = step(p[:, 0], -0.05, 0.05)
        w[:, LT] += (1 - a) * (1 - up) * skirt * share
        w[:, RT] += (1 - a) * (1 - up) * skirt * (1 - share)
    elif rig == "arm":
        arm(np.ones(len(p), np.float32))
    elif rig == "hand":
        side(LF, RF, np.ones(len(p), np.float32))
    elif rig == "legs":
        k = step(-y, -0.945, -0.800)
        s = step(-y, -0.565, -0.435)
        share = step(p[:, 0], -0.03, 0.03)
        w[:, HIPS] = 1 - k
        for t, sh, q in ((LT, LS, share), (RT, RS, 1 - share)):
            w[:, t] += k * (1 - s) * q
            w[:, sh] += k * s * q
    elif rig == "shin":
        side(LS, RS, np.ones(len(p), np.float32))
    elif rig == "thigh":
        side(LT, RT, np.ones(len(p), np.float32))
    return w / w.sum(1, keepdims=True)


def to_object(bm, name):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    ob = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(ob)
    return ob


def assemble(skins):
    """One object with every piece: the material of a face is the index of its piece."""
    whole = bpy.data.meshes.new("whole")
    for i in range(len(skins)):
        whole.materials.append(bpy.data.materials.new(f"p{i}"))
    bm = bmesh.new()
    for i, s in enumerate(skins):
        bmesh.ops.triangulate(s.bm, faces=s.bm.faces)
        tmp = bpy.data.meshes.new("t")
        s.bm.to_mesh(tmp)
        n = len(bm.faces)
        bm.from_mesh(tmp)
        bm.faces.ensure_lookup_table()
        for f in bm.faces[n:]:
            f.material_index = i
            f.smooth = True
        bpy.data.meshes.remove(tmp)
    bm.loops.layers.uv.new("uv")
    bm.to_mesh(whole)
    ob = bpy.data.objects.new("whole", whole)
    bpy.context.collection.objects.link(ob)
    return ob


def unwrap(ob, skins):
    """Unwraps the pieces of each layer in their own square, larger where `dense` asks for it."""
    me = ob.data
    for layer in (0, 1):
        bm = bmesh.new()
        bm.from_mesh(me)
        bm.faces.index_update()
        source = bm.faces.layers.int.new("source")
        for f in bm.faces:
            f[source] = f.index
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if skins[f.material_index].layer != layer], context="FACES")
        done = set()
        for f in bm.faces:
            for v in f.verts:
                if v not in done:
                    done.add(v)
                    v.co *= skins[f.material_index].dense
        copy = to_object(bm, "copy")
        bpy.context.view_layer.objects.active = copy
        copy.select_set(True)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=math.radians(62), island_margin=0.0025, area_weight=0.3, correct_aspect=False, scale_to_bounds=False)
        bpy.ops.object.mode_set(mode="OBJECT")
        done_bm = bmesh.new()
        done_bm.from_mesh(copy.data)
        source, uv = done_bm.faces.layers.int["source"], done_bm.loops.layers.uv.active
        out = me.uv_layers[0].data
        for f in done_bm.faces:
            for l, li in zip(f.loops, me.polygons[f[source]].loop_indices):
                assert True
                out[li].uv = l[uv].uv
        bpy.data.objects.remove(copy)


def corners(me, smooth):
    me.shade_smooth()
    me.set_sharp_from_angle(angle=math.radians(smooth))
    me.calc_loop_triangles()
    n = len(me.loop_triangles)
    get = lambda src, name, shape, t=np.float32: (lambda a: (src.foreach_get(name, a), a.reshape(shape))[1])(np.empty(int(np.prod(shape)), t))
    loops = get(me.loop_triangles, "loops", (n, 3), np.int32)
    verts = get(me.loop_triangles, "vertices", (n, 3), np.int32)
    piece = get(me.loop_triangles, "material_index", (n,), np.int32)
    pos = get(me.vertices, "co", (len(me.vertices), 3))
    uv = get(me.uv_layers[0].data, "uv", (len(me.loops), 2))
    normal = np.array([c.vector for c in me.corner_normals], np.float32)
    return loops, verts, piece, pos, uv, normal


def raster(tris, uv, size):
    """For each texel, its triangle and its place in it. `uv` has v upwards; the rows go down."""
    which = np.full((size, size), -1, np.int32)
    where = np.zeros((size, size, 3), np.float32)
    for t in tris:
        a, b, c = (uv[t] * (1, -1) + (0, 1)) * size - 0.5
        lo = np.maximum(np.floor(np.minimum(np.minimum(a, b), c)).astype(int), 0)
        hi = np.minimum(np.ceil(np.maximum(np.maximum(a, b), c)).astype(int) + 1, size)
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(area) < 1e-9 or (hi <= lo).any():
            continue
        x = np.arange(lo[0], hi[0], dtype=np.float32)
        y = np.arange(lo[1], hi[1], dtype=np.float32)[:, None]
        v = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area
        w = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
        u = 1 - v - w
        slack = -0.75 / max(1.0, math.sqrt(abs(area)))
        inside = (u >= slack) & (v >= slack) & (w >= slack)
        cell = which[lo[1] : hi[1], lo[0] : hi[0]]
        better = inside & ((cell < 0) | ((u >= 0) & (v >= 0) & (w >= 0)))
        cell[better] = t
        where[lo[1] : hi[1], lo[0] : hi[0]][better] = np.stack([u, v, w], -1)[better]
    return which, where


def spread(image, empty, times=12):
    """Colors grow over the empty texels, so that the small mips do not take the background."""
    image, empty = image.copy(), empty.copy()
    for _ in range(times):
        total, count = np.zeros_like(image), np.zeros(empty.shape, np.float32)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            full = ~np.roll(empty, (dy, dx), (0, 1))
            total += np.roll(image, (dy, dx), (0, 1)) * full[..., None]
            count += full
        grow = empty & (count > 0)
        image[grow] = total[grow] / count[grow][:, None]
        empty &= ~grow
    image[empty] = image[~empty].mean(0) if (~empty).any() else 0
    return image


class Fine:
    """A dense mesh to take points, normals and the shade of its folds from."""

    def __init__(self, v, t, fold=0.004, strength=0.45, soft=14):
        self.v, self.t = np.asarray(v, np.float32), np.asarray(t, np.int64)
        self.tree = BVHTree.FromPolygons(self.v.tolist(), self.t.tolist())
        self.n = self.normals(self.v)
        # How deep each vertex is under a smoothed copy of the mesh
        e = np.concatenate([self.t[:, [0, 1]], self.t[:, [1, 2]], self.t[:, [2, 0]]])
        e = np.concatenate([e, e[:, ::-1]])
        count = np.maximum(np.bincount(e[:, 0], minlength=len(self.v)), 1)
        s = self.v
        for _ in range(soft):
            s = np.stack([np.bincount(e[:, 0], s[e[:, 1], k], len(self.v)) / count for k in range(3)], 1)
        up = ((self.v - s) * self.n).sum(1)
        self.depth = np.clip(1 + np.clip(up / fold, -1, 0.35) * strength, 0.2, 1.3).astype(np.float32)

    def normals(self, v):
        a, b, c = (v[self.t[:, k]] for k in range(3))
        f = np.cross(b - a, c - a)
        n = np.stack([sum(np.bincount(self.t[:, k], f[:, i], len(v)) for k in range(3)) for i in range(3)], 1)
        return (n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)).astype(np.float32)

    def __call__(self, p):
        near = [self.tree.find_nearest(q) for q in p.tolist()]
        at = np.array([h[0] for h in near], np.float32)
        t = self.t[[h[2] for h in near]]
        a, b, c = (self.v[t[:, k]] for k in range(3))
        u, v, w = b - a, c - a, at - a
        dot = lambda x, y: (x * y).sum(1)
        uu, uv, vv, wu, wv = dot(u, u), dot(u, v), dot(v, v), dot(w, u), dot(w, v)
        d = np.maximum(uu * vv - uv * uv, 1e-16)
        k = np.clip(np.stack([vv * wu - uv * wv, uu * wv - uv * wu], 1) / d[:, None], 0, 1)
        k = np.concatenate([1 - k.sum(1, keepdims=True), k], 1)
        n = (self.n[t] * k[..., None]).sum(1)
        return at, n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9), (self.depth[t] * k).sum(1)[:, None]


TETRA = np.array([(1, -1, -1), (-1, -1, 1), (-1, 1, -1), (1, 1, 1)], np.float32)


def slope(f, p, e):
    return sum(k * f(p + k * e)[:, None] for k in TETRA) / (4 * e)


def mips(img, encode, srgb=False, renorm=False):
    out, a = b"", img.astype(np.float32) / 255
    if srgb:
        a[..., :3] **= 2.2
    while True:
        b = a.copy()
        if srgb:
            b[..., :3] **= 1 / 2.2
        out += encode(np.clip(b * 255 + 0.5, 0, 255).astype(np.uint8))
        if a.shape[0] == 4:
            return out
        a = (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4
        if renorm:
            xy = a[..., [3, 1]] * 2 - 1
            a[..., [3, 1]] = xy / np.maximum(1, np.linalg.norm(xy, axis=-1, keepdims=True)) * 0.5 + 0.5


def moved(fit, p, n):
    """Points and normals taken by `fit` from the body that was painted to another one."""
    n = n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    side = np.cross(n, np.where(np.abs(n[:, :1]) < 0.7, (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)))
    side /= np.linalg.norm(side, axis=1, keepdims=True)
    e = 0.0015
    a, b = (fit(p + d * e) - fit(p - d * e) for d in (side, np.cross(n, side)))
    out = np.cross(a, b)
    return fit(p), (out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)).astype(np.float32)


def write_character(out, name, skins, shoulder, neck, size=2048, fit=None, joints=None):
    """`fit` changes the size of the body when it is written, and `joints` are its shoulder and its neck."""
    ob = assemble(skins)
    print("[lab] triangles of each piece:", *(len(s.bm.faces) for s in skins))
    unwrap(ob, skins)
    loops, verts, piece, pos, uv, normal = corners(ob.data, 60)
    print(f"[lab] {len(loops)} triangles")

    # Shade of the corners, per vertex
    tree, fan = BVHTree.FromPolygons(pos.tolist(), verts.tolist()), rays(48)
    vn = np.zeros_like(pos)
    np.add.at(vn, verts.ravel(), normal[loops.ravel()])
    shade = np.ones(len(pos), np.float32)
    owner = np.zeros(len(pos), int)
    owner[verts.ravel()] = np.repeat(piece, 3)
    for i in range(len(pos)):
        n = V(vn[i]).normalized()
        q, at = n.to_track_quat("Z", "Y"), V(pos[i]) + n * 0.0015
        total = got = 0.0
        for d, w in fan:
            hit = tree.ray_cast(at, q @ d, 0.10)[3]
            total += w
            got += w * (1 if hit is None else 0.8 * hit / 0.10)
        shade[i] = 1 - (1 - got / total) * 0.80 * skins[owner[i]].ao

    color, detail = np.zeros((2, size, size, 4), np.uint8), np.zeros((2, size // 2, size // 2, 4), np.uint8)
    color[..., 3] = 255
    for layer in (0, 1):
        mine = np.nonzero(np.array([skins[p].layer == layer for p in piece]))[0]
        flat = uv[loops]
        for side, fine in ((size, False), (size // 2, True)):
            which, where = raster(mine, flat, side)
            ys, xs = np.nonzero(which >= 0)
            t, k = which[ys, xs], where[ys, xs][..., None]
            p = (pos[verts[t]] * k).sum(1)
            n = (normal[loops[t]] * k).sum(1)
            n /= np.linalg.norm(n, axis=1, keepdims=True)
            image = np.zeros((side, side, 4), np.float32)
            def bake(i, part):
                s = skins[i]
                q, m = p[part].copy(), n[part]
                fineN, depth = m, 1.0
                if s.fine is not None:
                    q, g, depth = s.fine(q)
                    fineN = np.where((g * m).sum(1, keepdims=True) > 0.2, g, m)
                elif s.shape is not None:
                    for _ in range(2):
                        q -= m * np.clip(s.shape(q), -0.004, 0.004)[:, None]
                    if fine or s.dense > 1.2:
                        g = slope(s.shape, q, 0.0009)
                        g /= np.maximum(np.linalg.norm(g, axis=1, keepdims=True), 1e-6)
                        fineN = np.where((g * m).sum(1, keepdims=True) > 0.25, g, m)
                if not fine:
                    c, _ = s.look(q, fineN, s.local(q))
                    c = c * depth * (shade[verts[t[part]]] * k[part][..., 0]).sum(1)[:, None]
                    image[ys[part], xs[part], :3] = np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 0) ** (1 / 2.4) - 0.055)
                    return
                if s.relief is not None:
                    g = slope(lambda a: s.relief(a, s.local(a)), q, 0.0008)
                    fineN = fineN - (g - fineN * (g * fineN).sum(1, keepdims=True))
                    fineN /= np.linalg.norm(fineN, axis=1, keepdims=True)
                tri = t[part]
                e1, e2 = pos[verts[tri, 1]] - pos[verts[tri, 0]], pos[verts[tri, 2]] - pos[verts[tri, 0]]
                d1, d2 = flat[tri, 1] - flat[tri, 0], flat[tri, 2] - flat[tri, 0]
                det = (d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0])[:, None]
                sign = np.sign(det)
                du = (e1 * d2[:, 1:] - e2 * d1[:, 1:]) * sign
                dv = -(e2 * d1[:, :1] - e1 * d2[:, :1]) * sign  # v goes down in the texture
                unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=1, keepdims=True), 1e-9)
                du, dv = unit(du - m * (du * m).sum(1, keepdims=True)), unit(dv - m * (dv * m).sum(1, keepdims=True))
                # The shader takes its derivatives with y down, which turns both axes around.
                image[ys[part], xs[part], 3] = 0.5 - 0.5 * (fineN * du).sum(1)
                image[ys[part], xs[part], 1] = 0.5 - 0.5 * (fineN * dv).sum(1)
                image[ys[part], xs[part], 0] = s.look(q, fineN, s.local(q))[1]

            # Each piece on its own thread: numpy works outside the lock of Python
            jobs = [(i, part) for i in np.unique(piece[t]) for sel in [np.nonzero(piece[t] == i)[0]] for part in np.array_split(sel, max(1, len(sel) // 60_000))]
            with ThreadPoolExecutor(4) as pool:
                list(pool.map(lambda j: bake(*j), jobs))
            image = np.clip(spread(image, which < 0) * 255 + 0.5, 0, 255).astype(np.uint8)
            if fine:
                detail[layer] = image
            else:
                color[layer, ..., :3] = image[..., :3]
        print(f"[lab] layer {layer}: {(which >= 0).mean():.0%} used")
    bc1 = lambda a: etcpak.compress_bc1(a.tobytes(), a.shape[1], a.shape[0])
    bc3 = lambda a: etcpak.compress_bc3(a.tobytes(), a.shape[1], a.shape[0])
    (out / f"{name}.tex").write_bytes(b"".join(mips(c, bc1, srgb=True) for c in color) + b"".join(mips(d, bc3, renorm=True) for d in detail))

    # Mesh, with its simpler levels
    packed, count, indices, ranges = bytearray(), 0, [], []
    whole = sum(len(p.vertices) - 2 for p in ob.data.polygons)
    for ratio in LODS:
        me = ob.data
        ratio = min(ratio, MOST / whole)
        if ratio < 1:
            d = ob.modifiers.new("lod", "DECIMATE")
            d.ratio = ratio
            bpy.context.view_layer.update()
            me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
            ob.modifiers.clear()
        loops, verts, piece, pos, uv, normal = corners(me, 60)
        w = np.zeros((len(pos), 13), np.float32)
        owner = np.zeros(len(pos), int)
        owner[verts.ravel()] = np.repeat(piece, 3)
        for i, s in enumerate(skins):
            at = owner == i
            if at.any():
                w[at] = weights(pos[at], s.rig, shoulder, neck)
        if fit is not None:
            corner = np.empty(normal.shape[0], np.int64)
            corner[loops.ravel()] = verts.ravel()
            normal, pos = moved(fit, pos[corner], normal)[1], fit(pos)
        layer = np.array([s.layer for s in skins])[piece]
        u16 = np.round(np.clip(uv * (1, -1) + (0, 1), 0, 1) * 65535).astype(int)
        seen, rows, tris = {}, [], np.empty((len(loops), 3), np.int64)
        for i, (ls, vs) in enumerate(zip(loops.tolist(), verts.tolist())):
            for j in range(3):
                n = normal[ls[j]]
                key = (vs[j], int(layer[i]), int(u16[ls[j]][0]), int(u16[ls[j]][1]), *(int(c) for c in np.round(n * 40)))
                if key not in seen:
                    seen[key] = len(rows)
                    rows.append((vs[j], int(layer[i]), key[2], key[3], n))
                tris[i, j] = seen[key]
        arm = np.zeros(len(rows), bool)
        for i, (v, l, a, b, n) in enumerate(rows):
            top = np.argsort(-w[v])[:4]
            q = np.round(w[v][top] / w[v][top].sum() * 255).astype(int)
            q[0] += 255 - q.sum()
            arm[i] = w[v][RU : LF + 1].sum() > 0.98
            packed += struct.pack("<3f4b2H4B4B", *pos[v], *np.round(n * 127).astype(int), l, a, b, *top, *q)
        arms = arm[tris].all(1)
        tris = np.concatenate([tris[arms], tris[~arms]])
        ranges.append((sum(len(i) for i in indices), tris.size, int(arms.sum()) * 3))
        indices.append((tris + count).ravel())
        count += len(rows)
        print(f"[lab] lod {ratio}: {len(tris)} triangles, {len(rows)} vertices, {arms.sum()} of the arms")
    assert count <= 65535
    index = np.concatenate(indices).astype("<u2")
    shoulder, neck = joints or (shoulder, neck)
    data = struct.pack("<4s2I", b"WCH1", count, len(index)) + b"".join(struct.pack("<3I", *r) for r in ranges) + struct.pack("<6f", *shoulder, *neck)
    for m in frames(shoulder, neck):
        data += np.array(m.inverted(), "<f4").T.tobytes()
    (out / f"{name}.chr").write_bytes(data + bytes(packed) + index.tobytes())
