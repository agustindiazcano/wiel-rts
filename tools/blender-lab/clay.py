"""Bodies made of clay: smooth unions of simple shapes in a grid, turned into a mesh by OpenVDB.

A shape is a function of an (N, 3) array of points that returns their distance to its surface."""

import math

import bmesh
import numpy as np
from mathutils import Vector
from mathutils.kdtree import KDTree

from lab import modify, outward

A = lambda *p: np.array(p, np.float32)


def ball(at, r):
    at, r = A(*at), np.broadcast_to(np.array(r, np.float32), 3)

    def f(p):
        q = (p - at) / r
        k = np.linalg.norm(q, axis=1)
        return k * (k - 1) / np.maximum(np.linalg.norm(q / r, axis=1), 1e-6)

    return f


def limb(a, b, ra, rb, flat=(1, 1, 1)):
    """A capsule from `a` to `b` with a radius at each end. `flat` stretches it on each axis."""
    s = A(*flat)
    a, b = A(*a) / s, A(*b) / s
    d = b - a

    def f(p):
        q = p / s - a
        k = np.clip(q @ d / (d @ d), 0, 1)
        return (np.linalg.norm(q - k[:, None] * d, axis=1) - (ra + (rb - ra) * k)) * s.min()

    return f


def brick(at, half, r=0.0, turn=None):
    at, half = A(*at), A(*half) - r

    def f(p):
        q = p - at
        if turn is not None:
            q = q @ np.array(turn.to_3x3(), np.float32)
        q = np.abs(q) - half
        return np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(1), 0) - r

    return f


def blend(k, *shapes):
    """Union with a soft joint of size `k`."""

    def f(p):
        d = shapes[0](p)
        for s in shapes[1:]:
            e = s(p)
            h = np.maximum(k - np.abs(d - e), 0) / k
            d = np.minimum(d, e) - h * h * k * 0.25
        return d

    return f


def carve(k, body, *tools):
    def f(p):
        d = body(p)
        for t in tools:
            e = -t(p)
            h = np.maximum(k - np.abs(d - e), 0) / k
            d = np.maximum(d, e) + h * h * k * 0.25
        return d

    return f


def grow(shape, by):
    return lambda p: shape(p) + -by


def both(shape):
    """The same on both sides of x = 0."""
    return lambda p: shape(np.abs(p) * A(1, 0, 0) + p * A(0, 1, 1))


def values(rng, cells):
    return rng.random((cells, cells, cells)).astype(np.float32) * 2 - 1


_GRID = values(np.random.default_rng(7), 32)


def noise3(p, scale, octaves=3):
    """Value noise of many points at once, about -1 to 1."""
    out, gain = np.zeros(len(p), np.float32), 0.6
    q = p * scale
    for _ in range(octaves):
        i = np.floor(q).astype(int)
        f = q - i
        f = f * f * (3 - 2 * f)
        v = 0
        for c in range(8):
            o = [(c >> k) & 1 for k in range(3)]
            w = np.prod([f[:, k] if o[k] else 1 - f[:, k] for k in range(3)], axis=0)
            v = v + w * _GRID[tuple((i[:, k] + o[k]) & 31 for k in range(3))]
        out += v * gain
        gain *= 0.5
        q = q * 2.03 + 11.7
    return out


def cells(p, scale, seed=3):
    """Distances to the two closest points of a scattered set: cracks are where they are alike."""
    rng = np.random.default_rng(seed)
    table = rng.random((16, 16, 16, 3)).astype(np.float32)
    q = p * scale
    i = np.floor(q).astype(int)
    one, two = np.full(len(p), 9.0, np.float32), np.full(len(p), 9.0, np.float32)
    for x in (-1, 0, 1):
        for y in (-1, 0, 1):
            for z in (-1, 0, 1):
                j = i + (x, y, z)
                d = np.linalg.norm(j + table[tuple((j & 15).T)] - q, axis=1)
                two = np.where(d < one, one, np.minimum(two, d))
                one = np.minimum(one, d)
    return one, two


def mesh(shape, lo, hi, step, faces=None):
    """Turns a shape into triangles, with at most `faces` of them."""
    import openvdb  # only generators using this backend require the optional binding
    K = 4  # first a coarse look, then only the points close to the surface
    size = [(int(math.ceil((b - a) / step)) // K + 1) * K for a, b in zip(lo, hi)]
    axes = [a + np.arange(n, dtype=np.float32) * step for a, n in zip(lo, size)]
    many = lambda p: np.concatenate([shape(q) for q in np.array_split(p, max(1, len(p) // 200_000))]) if len(p) else np.zeros(0, np.float32)
    coarse = np.stack(np.meshgrid(*[x[::K] + step * (K - 1) / 2 for x in axes], indexing="ij"), -1).reshape(-1, 3)
    near = many(coarse).reshape([n // K for n in size])
    big = np.repeat(np.repeat(np.repeat(near, K, 0), K, 1), K, 2)
    at = np.nonzero(np.abs(big) < step * K * 2.2)
    d = np.sign(big) * 9
    d[at] = many(np.stack([x[i] for x, i in zip(axes, at)], 1).astype(np.float32))
    far = 3 * step
    vdb = openvdb.FloatGrid(far)
    vdb.copyFromArray(np.clip(d, -far, far).astype(np.float32))
    pts, tris, quads = vdb.convertToPolygons(isovalue=0.0, adaptivity=0.0)
    bm = bmesh.new()
    verts = [bm.verts.new(p) for p in (pts * step + np.array(lo, np.float32)).tolist()]
    for f in [*tris.tolist(), *quads.tolist()]:
        try:
            bm.faces.new([verts[i] for i in f])
        except ValueError:
            pass
    outward(bm)
    if faces and len(bm.faces) * 2 > faces:
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm = modify(bm, "DECIMATE", ratio=faces / len(bm.faces))
    return bm
