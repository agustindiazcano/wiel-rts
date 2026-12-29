"""What the dressed people share: cloth that is really draped, a face from the anatomy, and what is sewn on.

A garment starts as a smooth shape a little larger than the body; the cloth of Blender lets it fall on
the body, and its folds are baked from there. The faces come from `anatomy/` (Blender Studio, CC0)."""

import hashlib
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bpy
from bake import *
from clay import *
from figure import *
from lab import *

c3 = lambda h: np.array(srgb(h), np.float32)
skins = []
arm_x = lambda p: np.abs(p[:, 0])
every = lambda x, pitch: np.abs((x / pitch) % 1 - 0.5) * pitch  # distance to the closest of many lines
weave = lambda p: noise3(p, 520, 1) * 0.00016


def line(x, wide):
    """1 on a line at x = 0, 0 away from it."""
    return np.clip(1.5 - np.abs(x) / wide, 0, 1)


def star(r, a, size):
    """1 inside a star of five points; `a` is 0 at one of them."""
    k = np.abs((a / (math.tau / 5) + 0.5) % 1 - 0.5) * math.tau / 5
    valley, wide = size * 0.42, math.pi / 5
    return r < size * valley * math.sin(wide) / (valley * np.sin(wide - k) + size * np.sin(k))


stitch = lambda along, away: line(away, 0.0009) * (((along / 0.0045) % 1) < 0.62)


def grain(p, k=1.0):
    return 1 + noise3(p, 420, 1)[:, None] * 0.06 * k + noise3(p, 9, 2)[:, None] * 0.09


def ridges(p, k, seed=0.0):
    """Folds of cloth: noise that is sharp at the top."""
    return (0.5 - np.abs(noise3(p + seed, k, 2))) * 2


def add(bm, look, rig, both_=False, **kw):
    skins.append(Skin(bm, look, rig, **kw))
    if both_:
        p = Piece(bm.copy()).mirror()
        k = dict(kw)
        flip = Matrix.Scale(-1, 4, V((1, 0, 0)))
        if k.get("shape"):
            k["shape"] = mirrored(k["shape"])
        if k.get("relief"):
            one = k["relief"]
            k["relief"] = lambda q, l: one(q * A(-1, 1, 1), l)
        m = k.pop("m", None)
        s = Skin(p.bm, look, rig, **k)
        if m is not None:
            s.inv = np.array((flip @ m).inverted(), np.float32)
        skins.append(s)


def arrays(bm):
    me = bpy.data.meshes.new("a")
    bm.to_mesh(me)
    me.calc_loop_triangles()
    v, t = np.empty(len(me.vertices) * 3, np.float32), np.empty(len(me.loop_triangles) * 3, np.int32)
    me.vertices.foreach_get("co", v)
    me.loop_triangles.foreach_get("vertices", t)
    bpy.data.meshes.remove(me)
    return v.reshape(-1, 3), t.reshape(-1, 3)


def soup(v, t):
    bm = bmesh.new()
    verts = [bm.verts.new(p) for p in v.tolist()]
    for f in t.tolist():
        try:
            bm.faces.new([verts[i] for i in f])
        except ValueError:
            pass
    return bm


def reduce(bm, faces):
    bmesh.ops.triangulate(bm, faces=bm.faces)
    return modify(bm, "DECIMATE", ratio=faces / len(bm.faces)) if len(bm.faces) > faces else bm


class Solid:
    """A shape read once in a grid, to ask it many times: its distance and its slope."""

    def __init__(self, shape, lo, hi, cell=0.011):
        self.lo, self.cell = A(*lo) - 0.06, cell
        n = np.ceil((A(*hi) + 0.06 - self.lo) / cell).astype(int) + 1
        at = np.stack(np.meshgrid(*[self.lo[i] + np.arange(n[i]) * cell for i in range(3)], indexing="ij"), -1).reshape(-1, 3).astype(np.float32)
        self.d = np.concatenate([shape(q) for q in np.array_split(at, len(at) // 100_000 + 1)]).reshape(n).astype(np.float32)
        self.n = n

    def __call__(self, p):
        q = np.clip((p - self.lo) / self.cell, 0, self.n - 1.001)
        i = q.astype(np.int32)
        f = q - i
        x, y, z = i.T
        a = [self.d[x + k, y + j, z] * (1 - f[:, 2]) + self.d[x + k, y + j, z + 1] * f[:, 2] for k in (0, 1) for j in (0, 1)]
        return (a[0] * (1 - f[:, 1]) + a[1] * f[:, 1]) * (1 - f[:, 0]) + (a[2] * (1 - f[:, 1]) + a[3] * f[:, 1]) * f[:, 0]


def settle(v, faces, body, skin, held, slack, steps, bend, out):
    """Cloth as points and threads, each a little longer than it was, falling on a shape."""
    pairs, across = set(), {}
    for f in faces:
        n = len(f)
        for k in range(n):
            a, b = f[k], f[(k + 1) % n]
            pairs.add((min(a, b), max(a, b)))
            across.setdefault((min(a, b), max(a, b)), []).append(f[(k + 2) % n])
    threads = np.array(sorted(pairs))
    diagonals = np.array([(f[k], f[k + 2]) for f in faces if len(f) == 4 for k in (0, 1)]).reshape(-1, 2)
    # Points two threads away keep the cloth from folding on itself
    far = np.array([(o[0], o[1]) for o in across.values() if len(o) == 2 and o[0] != o[1]])
    e = np.concatenate([threads, diagonals, far])
    k = np.concatenate([np.full(len(threads), 1.0), np.full(len(diagonals), 0.35), np.full(len(far), bend)]).astype(np.float32)
    d = v[e[:, 1]] - v[e[:, 0]]
    more = slack((v[e[:, 1]] + v[e[:, 0]]) / 2)
    length = np.linalg.norm(d * (1 + more), axis=1)
    free = (1 - held).astype(np.float32)[:, None]
    count = np.maximum(np.bincount(e.ravel(), np.repeat(k, 2), len(v)), 1e-3)[:, None]
    v = v + (noise3(v, 26, 2)[:, None] * 0.0035 + 0.001) * free * (slope(body, v, 0.004))
    start, last = v.copy(), v.copy()
    fall = np.array((0, -0.000004, 0), np.float32)
    for i in range(steps):
        v, last = v + ((v - last) * 0.96 + fall) * free, v
        d = v[e[:, 1]] - v[e[:, 0]]
        now = np.maximum(np.linalg.norm(d, axis=1), 1e-6)
        move = d * ((now - length) / now * 0.5 * k)[:, None]
        push = np.stack([np.bincount(e[:, 0], move[:, a], len(v)) - np.bincount(e[:, 1], move[:, a], len(v)) for a in range(3)], 1)
        v = v + (push / count * 1.7 * free).astype(np.float32)
        if i % 2 == 0 or i > steps - 4:
            deep = body(v) - 0.003
            hit = np.nonzero(deep < 0)[0]
            if len(hit):
                g = slope(body, v[hit], 0.002)
                v[hit] -= g / np.maximum(np.linalg.norm(g, axis=1, keepdims=True), 1e-6) * deep[hit][:, None]
                last[hit] = v[hit] - (v[hit] - last[hit]) * 0.3  # it rubs
            wide = skin(v) - out
            hit = np.nonzero(wide > 0)[0]
            if len(hit):
                v[hit] -= slope(skin, v[hit], 0.002) * (wide[hit] * 0.5)[:, None]
        v = start * (1 - free) + v * free if i % 25 == 0 else v
    return v


def drape(cloth, body, lo, hi, faces, pin, open_, slack=0.05, step_=0.010, steps=260, bend=0.10, out=0.012):
    """Lets `cloth` fall on `body`, both shapes. `pin(p)` says how held each point is, `open_(p)` where there
    is no cloth, `slack(p)` how much longer it is on each axis and `out` how far it may stand out. Returns the simple mesh and its `Fine`."""
    began = time.time()
    bm = mesh(cloth, lo, hi, step_)
    middle = np.array([f.calc_center_median() for f in bm.faces], np.float32)
    bm.faces.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[bm.faces[i] for i in np.nonzero(open_(middle))[0]], context="FACES")
    bm.verts.index_update()
    v = np.array([x.co for x in bm.verts], np.float32)
    solid, held = Solid(body, lo, hi), np.clip(pin(v), 0, 1)
    # The same garment is not draped twice
    key = hashlib.sha1(b"".join(np.asarray(x, np.float32).tobytes() for x in (v, solid.d, held, slack(v), [steps, bend, out]))).hexdigest()
    kept = Path(__file__).parents[2] / "target" / "drape" / f"{key}.npy"
    if kept.exists():
        v = np.load(kept)
    else:
        v = settle(v, [[x.index for x in f.verts] for f in bm.faces], solid, Solid(cloth, lo, hi), held, slack, steps, bend, out)
        kept.parent.mkdir(parents=True, exist_ok=True)
        np.save(kept, v)
    for x, p in zip(bm.verts, v.tolist()):
        x.co = p
    print(f"[lab] draped {len(v)} points in {time.time() - began:.1f} s", flush=True)
    simple = bm.copy()
    # The dense one is rounder than its steps
    bm = modify(bm, "SMOOTH", factor=0.5, iterations=2)
    bm = modify(bm, "SUBSURF", levels=1, render_levels=1)
    v, t = arrays(bm)
    simple = modify(simple, "SMOOTH", factor=0.5, iterations=2)
    # Its edges are folded inside, so that nobody sees the back of the cloth
    rim = [e for e in simple.edges if e.is_boundary]
    if rim:
        simple.normal_update()
        new = bmesh.ops.extrude_edge_only(simple, edges=rim)["geom"]
        for q in (g for g in new if isinstance(g, bmesh.types.BMVert)):
            around = V((0, 0, 0))
            for e in q.link_edges:
                o = e.other_vert(q)
                around += o.normal
            q.co -= around.normalized() * 0.012
    return reduce(simple, faces), Fine(v, t, fold=0.006, strength=0.55, soft=30)


def dust(c, p, k=1.0):
    low = np.clip((0.55 - p[:, 1]) / 0.5, 0, 1)[:, None] * 0.35 + np.clip(noise3(p, 5, 2), 0, 1)[:, None] * 0.12
    return c + (c3(0xA8936E) - c) * np.clip(low * k, 0, 0.7)


def boots(S, leather_, rand, tread_, lace_, dirty=0.5, rough=0.88):
    """Laced boots, in the axes of the shin `S`; the ground is at y = -0.5."""
    G = -SHIN - BOOT
    shaft = limb((0, -0.29, -0.022), (0, -0.44, -0.020), 0.054, 0.049)
    upper_boot = blend(0.05, shaft, limb((0, G + 0.060, -0.040), (0, G + 0.055, 0.02), 0.043, 0.044), limb((0, G + 0.075, 0.01), (0.002, G + 0.046, 0.115), 0.040, 0.035, (1.06, 1, 1)), ball((0.002, G + 0.046, 0.122), (0.044, 0.034, 0.040)))


    def sole(p):
        """The outline of the boot, a little wider, with a notch before the heel."""
        q = p.copy()
        q[:, 1] = G + 0.046
        d = np.maximum(upper_boot(q) - 0.0045, p[:, 1] - G - 0.026)
        return np.maximum(d, np.minimum(p[:, 1] - G - 0.008, 0.026 - np.abs(p[:, 2] + 0.002)))


    def boot(p):
        d = np.minimum(blend(0.003, upper_boot, sole)(p), 9)
        return np.maximum(d, G + 0.0005 - p[:, 1])


    def tongue(p):
        """Along the laces, how far a point is to the side, and whether it is at the front."""
        up = p[:, 1] - G
        front = (p[:, 2] > -0.005) & (up > 0.075) & (up < 0.205) & ((p[:, 2] < 0.075) | (up > 0.09))
        return up, p[:, 0], front


    def boot_look(p, n, l):
        up, x, front = tongue(l)
        leather = leather_ * grain(p, 1.4) * (1 - np.clip(noise3(l, 26, 2), 0, 1)[:, None] * 0.35)
        c = np.where((up < 0.0255)[:, None], rand * grain(p), leather)
        c = np.where((up < 0.0125)[:, None], tread_, c)
        lace = front & (np.abs(x) < 0.024) & ((every(up + np.abs(x) * 0.55, 0.0165) < 0.0026) | (np.abs(np.abs(x) - 0.022) < 0.0028))
        c = np.where((front & (np.abs(x) < 0.018))[:, None], c * 0.72, c)
        c = np.where(lace[:, None], lace_, c)
        seam = np.maximum(line(l[:, 2] - 0.066 - np.abs(x) * 0.25, 0.0011), line(up - 0.128 - l[:, 2] * 0.35, 0.0011) * (l[:, 2] < 0.0))
        return dust(c * (1 - 0.45 * seam)[:, None], p, dirty), np.where(up < 0.0255, 0.75, rough).astype(np.float32)


    def boot_relief(p, l):
        up, x, front = tongue(l)
        lace = front & (np.abs(x) < 0.024) & ((every(up + np.abs(x) * 0.55, 0.0165) < 0.0026))
        tread = (up < 0.0125) * (every(l[:, 2], 0.016) < 0.0035)
        return lace * 0.0018 - tread * 0.003 + noise3(l, 190, 1) * 0.00025 - line(l[:, 2] - 0.066 - np.abs(x) * 0.25, 0.0011) * 0.0008


    add(mesh(boot, (-0.07, G - 0.02, -0.11), (0.07, -0.27, 0.19), 0.0038, 1150), boot_look, "shin", True, m=S, shape=placed(S, boot), relief=boot_relief)


# --- Bands, straps and tubes
def band(shape, m, y0, y1, thick):
    inv = np.array(m.inverted(), np.float32)

    def f(p):
        y = p @ inv[1, :3] + inv[1, 3]
        return np.maximum(shape(p) - thick, np.abs(y - (y0 + y1) / 2) - abs(y1 - y0) / 2)

    return f


def curve_(pts, steps=4):
    pts, out = [V(p) for p in pts], []
    for i in range(len(pts) - 1):
        a, b, c, d = pts[max(i - 1, 0)], pts[i], pts[i + 1], pts[min(i + 2, len(pts) - 1)]
        out += [0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3) for t in (k / steps for k in range(steps))]
    return out + [pts[-1]]


def ribbon(path, wide, thick, out_):
    """A flat strap along `path`; `out_(p)` says which way its face looks."""
    fine = curve_(path)
    bm, rows = bmesh.new(), []
    for i, p in enumerate(fine):
        along = (fine[min(i + 1, len(fine) - 1)] - fine[max(i - 1, 0)]).normalized()
        n = V(out_(p))
        n = (n - along * n.dot(along)).normalized()
        s = along.cross(n)
        rows.append([bm.verts.new(p + s * a * wide / 2 + n * b * thick) for a, b in ((-1, 0), (-1, 1), (1, 1), (1, 0))])
    for a, b in zip(rows, rows[1:]):
        for k in range(4):
            bm.faces.new((a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]))
    bm.faces.new(rows[0][::-1])
    bm.faces.new(rows[-1])
    outward(bm)
    return bm


from_head = lambda c: (lambda p: p - V(c))


class Stick:
    """Finds the axes of something stuck to a shape: +Z looks outside."""

    def __init__(self, bm, lean=0.35):
        self.tree, self.lean = BVHTree.FromBMesh(bm), lean

    def __call__(self, x, y, back=False, turn=0.0, out_=0.018, side=False, toward=None):
        if toward is not None:  # degrees around the body, from the front to the left
            a = math.radians(toward)
            d = V((math.sin(a), 0, math.cos(a)))
            o, d = V((x, y, 0)) + d * 0.6, -d
        elif side:
            o, d = V((0.6 * (1 if x > 0 else -1), y, 0.0)), V((-1 if x > 0 else 1, 0, 0))
        else:
            o, d = V((x, y, -0.6 if back else 0.6)), V((0, 0, 1 if back else -1))
        at, n, _, _ = self.tree.ray_cast(o, d)
        n = V((n.x, n.y * self.lean, n.z)).normalized()
        x_ = V((0, 1, 0)).cross(n).normalized()
        return Matrix.Translation(at + n * out_) @ Matrix((x_, n.cross(x_), n)).transposed().to_4x4() @ rot("z", turn)


def pouch(size, m, paint, tape_=None, rig="body", flap=0.42, turn=0.0, rough=0.88):
    """A cloth box with a flap, a seam around it and a strap with its buckle."""
    w, h, d = size
    shape = lambda p: np.minimum(brick((0, 0, d / 2), (w / 2, h / 2, d / 2), 0.011)(p) - 0.0035 * np.cos(p[:, 0] / w * 3) * np.cos(p[:, 1] / h * 3) - noise3(p, 24, 2) * 0.0016, brick((0, h / 2 - h * flap / 2 + 0.003, d / 2 + 0.002), (w / 2 + 0.0025, h * flap / 2, d / 2 + 0.0035), 0.009)(p))

    def look_(p, n, l):
        c = paint(p, n) * grain(p)
        edge = np.minimum(w / 2 - np.abs(l[:, 0]), h / 2 - np.abs(l[:, 1]))
        c = c * (1 - 0.35 * stitch(l[:, 0] + l[:, 1], edge - 0.006) - 0.4 * line(l[:, 1] - (h / 2 - h * flap + 0.003), 0.0020))[:, None]
        if tape_ is not None:
            tape = (np.abs(l[:, 0]) < 0.0125) & (l[:, 2] > d * 0.55)
            clip = tape & (np.abs(l[:, 1] - (h / 2 - h * flap - 0.004)) < 0.012)
            c = np.where(tape[:, None], tape_ * grain(p, 2), c)
            c = np.where(clip[:, None], c3(0x2A2723), c)
        return c, np.full(len(p), rough, np.float32)

    def relief(p, l):
        r = weave(p) - line(np.minimum(w / 2 - np.abs(l[:, 0]), h / 2 - np.abs(l[:, 1])) - 0.006, 0.0014) * 0.0009
        if tape_ is not None:
            tape = (np.abs(l[:, 0]) < 0.0125) & (l[:, 2] > d * 0.55)
            r = r + tape * 0.0014 + (tape & (np.abs(l[:, 1] - (h / 2 - h * flap - 0.004)) < 0.012)) * 0.0025
        return r

    k = 0.02
    m = m @ rot("z", turn)
    faces = 210 if w * h > 0.012 else 160
    add(mesh(shape, (-w / 2 - k, -h / 2 - k, -k), (w / 2 + k, h / 2 + k, d + k), 0.0048, faces), look_, rig, m=m, shape=placed(m, shape), relief=relief)


# --- The face
class Head:
    """`who` is male or female. `at` is where its eyes go, and `size` how large it is."""

    def __init__(self, who, at, size=1.0):
        d = np.load(Path(__file__).parent / "anatomy" / f"{who}_head.npz")
        self.v, self.t, self.eyes = d["v"] * size + A(*at), d["t"], d["eyes"] * size + A(*at)
        # The neck is cut where the collar hides it; what is under the chin stays
        q = (self.v - A(*at)) / size
        keep = (q[:, 1] > -0.115) | ((q[:, 1] > -0.140) & (q[:, 2] > -0.050)) | (np.hypot(q[:, 0], q[:, 2] + 0.078) < 0.058 + np.clip(q[:, 1] + 0.150, 0, 1) * 0.35)
        self.t = self.t[keep[self.t].all(1)]
        self.at, self.size, self.woman = A(*at), size, who == "female"
        self.fine = Fine(self.v, self.t, fold=0.0022, strength=0.42, soft=26)
        self.tree = self.fine.tree

    def on(self, p, lift=0.0025):
        """The point of the face closest to `p`, given from the eyes."""
        at, n, _, _ = self.tree.find_nearest(V(p) * self.size + V(self.at))
        return at + n * lift

    def near(self, p):
        """Distance to the skin, negative inside, for what is worn on the head."""
        out = np.empty(len(p), np.float32)
        for i, q in enumerate(p.tolist()):
            at, n, _, d = self.tree.find_nearest(q)
            out[i] = d if (V(q) - at).dot(n) > 0 else -d
        return out

    def look(self, tone, lips, brow, crop=None, stubble=0.0, thick=0.0042, lash=0.0):
        """Colors of a face. `crop` is a color of short hair, `lash` how much makeup it has."""

        def f(p, n, l):
            q = (p - self.at) / self.size
            x, y, z = np.abs(q[:, 0]), q[:, 1], q[:, 2]
            soft = lambda a, b, c, r: np.exp(-(((x - a) / r[0]) ** 2) - (((y - b) / r[1]) ** 2)) * (z > c)
            c = np.broadcast_to(tone, p.shape) * (1 + noise3(q, 34, 3)[:, None] * 0.07 + noise3(q, 240, 2)[:, None] * 0.05)
            blood = soft(0.046, -0.034, -0.05, (0.020, 0.020)) * 0.55 + soft(0, -0.034, 0.0, (0.014, 0.014)) * 0.75 + (x > 0.076) * (z < -0.05) * 0.7 + soft(0.034, 0.0, -0.02, (0.022, 0.012)) * 0.35
            c = c * (1 - np.clip(blood, 0, 1)[:, None] * A(0.03, 0.22, 0.24))
            c = c * (1 - soft(0.030, -0.012, -0.02, (0.017, 0.006))[:, None] * A(0.10, 0.15, 0.10))  # under the eyes
            c = c * (1 + soft(0, 0.052, 0, (0.035, 0.022))[:, None] * 0.07)
            freckle = np.clip(noise3(q, 420, 1) - 0.42, 0, 1) * (z > -0.03)
            c = c * (1 - freckle[:, None] * A(0.35, 0.55, 0.65))
            if stubble:
                jaw = step(-y, 0.046, 0.070) * step(z, -0.075, -0.040) * np.where(y > -0.108, 1, step(y, -0.150, -0.112))
                jaw = np.clip(jaw + soft(0, -0.055, 0, (0.024, 0.006)), 0, 1) * (1 - soft(0.022, -0.050, 0, (0.010, 0.008)))
                dots = 0.55 + 0.75 * noise3(q, 900, 1)
                c = c * (1 - np.clip(jaw * dots * stubble, 0, 1)[:, None] * A(0.50, 0.44, 0.36))
            line_ = -0.0672 if self.woman else -0.0715
            half = 0.0235 if self.woman else 0.0265
            up, low = (0.0072, 0.0098) if self.woman else (0.0056, 0.0088)
            k = np.clip(1 - (x / half) ** 2, 0, 1)
            bow = up * k ** 0.75 * (1 - 0.22 * np.exp(-((x / 0.0035) ** 2)))
            mouth = np.clip(np.minimum((bow - (y - line_)) / 0.0011, ((y - line_) + low * k ** 0.6) / 0.0016), 0, 1) * (z > -0.02) * (x < half)
            c = c + (lips * (1 + noise3(q * A(5, 1, 1), 190, 1)[:, None] * 0.14) - c) * (mouth * 0.85)[:, None]
            parting = line(y - line_ + 0.0012 * (x / half) ** 2, 0.0009) * (x < half * 1.02) * (z > -0.02)
            c = c * (1 - 0.65 * parting)[:, None]
            # Brows, hair by hair
            b = np.clip((x - 0.012) / 0.041, 0, 1)
            arch = 0.0185 + 0.0050 * np.sin(np.clip(b * 1.25, 0, 1) * 2.5) - 0.004 * b**3
            wide = thick * (1 - b * 0.62) * np.clip(b * 9, 0.35, 1)
            hairs = noise3(np.stack([q[:, 0] * 0.8 + np.sign(q[:, 0]) * q[:, 1] * 0.9, q[:, 1] * 0.45 - x * 0.35, q[:, 2] * 0], 1), 900, 1)
            arc = np.clip((wide - np.abs(y - arch)) / 0.0013, 0, 1) * (x > 0.011) * (x < 0.054) * (z > -0.03)
            c = c + (brow - c) * np.clip(arc * (0.95 + hairs * 0.30), 0, 0.95)[:, None]
            # The edge of the lids, with the lashes
            for e in self.eyes:
                r = np.linalg.norm(p - e, axis=1) / self.size
                d = q[:, :2] - ((e - self.at) / self.size)[:2]
                edge = np.clip((0.01355 - r) / 0.0006, 0, 1) * (z > -0.012)
                c = c * (1 - edge[:, None] * np.where(d[:, 1] > -0.002, 0.80, 0.38)[:, None])
                if lash:
                    lid = np.clip((0.0152 - r) / 0.0012, 0, 1) * (d[:, 1] > 0) * (z > -0.012)
                    c = c * (1 - lid[:, None] * lash * A(0.45, 0.55, 0.50))
            if crop is not None:
                edge = (z < -0.062 + np.clip(y - 0.02, 0, 0.1) * 0.5) & (y > -0.030 - np.clip(-z - 0.1, 0, 0.07) * 0.5) & (x < 0.0775) | (y > 0.066 - x * 0.25)
                thin = (noise3(q, 800, 1) < -0.40)[:, None]  # the scalp shows a little between the hairs
                c = np.where(edge[:, None], np.where(thin, crop * 0.8 + c * 0.2, crop * grain(p)), c)
            wet = np.clip(mouth * 0.9, 0, 1)
            shine = 0.58 - 0.10 * soft(0, -0.02, 0, (0.016, 0.03)) - 0.07 * soft(0, 0.05, 0, (0.03, 0.02))
            return c, (shine * (1 - wet) + 0.38 * wet).astype(np.float32)

        return f

    def pores(self, p, l):
        q = (p - self.at) / self.size
        lips = (np.abs(q[:, 0]) < 0.026) & (np.abs(q[:, 1] + 0.070) < 0.010) & (q[:, 2] > -0.02)
        return noise3(q, 620, 2) * 0.00010 * ~lips + lips * noise3(q * A(5, 1, 1), 190, 1) * 0.00014

    def dress(self, faces, look, iris, dense=2.0):
        """The skin and the two eyes."""
        add(reduce(soup(self.v, self.t), faces), look, "neck", fine=self.fine, relief=self.pores, dense=dense)

        def eye(p, n, l):
            r = np.hypot(l[:, 0], l[:, 1]) / self.size
            r = np.where(l[:, 2] > 0, r, 1)
            a = np.arctan2(l[:, 1], l[:, 0])
            fibers = noise3(np.stack([np.cos(a) * 9, np.sin(a) * 9, r * 90], 1), 1.6, 2)
            white = c3(0xAFA59C) * (1 - np.clip(r - 0.006, 0, 0.006)[:, None] * A(18, 40, 44))
            c = np.where((r < 0.0060)[:, None], iris * (1.05 + fibers * 0.55)[:, None] * np.clip((0.0064 - r) / 0.0016, 0.25, 1)[:, None], white)
            c = np.where((r < 0.0023)[:, None], c3(0x030303), c)
            glint = np.hypot(l[:, 0] - 0.0020, l[:, 1] - 0.0026) < 0.0011
            shade_ = np.clip(1.0 - (l[:, 1] / self.size - 0.0015) * 95, 0.45, 1)  # the shadow of the upper lid
            return np.where(glint[:, None], A(0.9, 0.9, 0.9), c * shade_[:, None]), np.full(len(p), 0.10, np.float32)

        for e in self.eyes:
            bm = bmesh.new()
            bmesh.ops.create_uvsphere(bm, u_segments=14, v_segments=9, radius=0.01195 * self.size)
            bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.calc_center_median().z < 0.001], context="FACES")
            add(bm, eye, "head", m=Matrix.Translation(V(e)), dense=3.2, ao=0.25)
