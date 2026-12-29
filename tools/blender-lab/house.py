"""Classic American house: a foursquare of about 1915, from photographs of real ones (see README): clapboard
over a stone base, porch with pairs of columns, hip roof with dormers. Two floors that can be walked, with
hall, living room with fireplace, dining room, kitchen, three bedrooms, nursery and bathroom. Its doors
open and the two panes of each window break. The front looks to +Z."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from kit import *

out = start()
kit = Kit("House")
G, U, TOP = 0.60, 3.50, 6.15  # ground floor, upper floor, last ceiling
CEIL = 3.25
X, Z = 5.0, 4.5
OUT, IN = 0.20, 0.12
SIDING, TRIM, SLATE = srgb(0xBACBD9), srgb(0xF1F0EA), srgb(0x3E4246)
OAK, WALNUT, PINE = srgb(0x9A6A3C), srgb(0x4E2F1C), srgb(0xC49A66)
STONE, BRICK, BRASS = srgb(0xA79C88), srgb(0x8A3E2C), srgb(0xC09A48)
rng = np.random.default_rng(11)


def put(bm, color=None, mat="plain", node="-", **more):
    kit.add(bm, color, mat, part=node, **more)


def at(bm, *m):
    for k in m:
        bm.transform(k if isinstance(k, Matrix) else Matrix.Translation(V(k)))
    return bm


for name in ("Rooms", "Things", "Upstairs", "Roof", "Walls"):
    kit.body(name)

# --- Plan. A wall: axis it runs along, its place in the other one, from, to, bottom, top, thickness, holes
# (from, to, bottom, top)
SASH = (0.98, 1.62)  # hole of a window
SILL = 0.78


def win(c, base, w=SASH[0], h=SASH[1], sill=SILL):
    return (c - w / 2, c + w / 2, base + sill, base + sill + h)


def way(c, base, w=0.92, h=2.10):
    return (c - w / 2, c + w / 2, base, base + h)


SMALL = (0.72, 0.95)
LOW, HIGH = (G - 0.02, CEIL), (U, TOP)
walls = [
    # Outside
    ("x", Z - OUT / 2, -X, X, G - 0.02, TOP, OUT, [win(-3.6, G), win(-1.4, G), way(2.05, G, 1.06, 2.16), win(4.15, G, *SMALL, 1.25), win(-3.3, U), win(-1.0, U), win(3.0, U)]),
    ("x", -Z + OUT / 2, -X, X, G - 0.02, TOP, OUT, [win(-2.6, G), win(1.9, G, 1.30, 1.10, 1.22), way(4.05, G, 0.92, 2.10), win(-3.4, U), win(-1.0, U), win(1.9, U, *SMALL, 1.25), win(4.0, U)]),
    ("z", -X + OUT / 2, -Z + OUT, Z - OUT, G - 0.02, TOP, OUT, [win(-3.2, G), win(-1.4, G), win(3.75, G, *SMALL, 1.30), win(0.95, G, *SMALL, 1.30), win(-2.2, U), win(0.95, U, *SMALL, 1.30), win(3.75, U, *SMALL, 1.30)]),
    ("z", X - OUT / 2, -Z + OUT, Z - OUT, G - 0.02, TOP, OUT, [win(-2.3, G, *SMALL, 1.25), win(1.2, U, 0.98, 1.30, 1.10), win(-3.0, U), win(3.65, U)]),
    # Ground floor
    ("z", 0.90, 0.0, Z - OUT, *LOW, IN, [(1.30, 3.30, G, G + 2.25)]),
    ("x", 0.0, -X + OUT, 0.96, *LOW, IN, [(-3.7, -1.5, G, G + 2.25)]),
    ("z", 0.0, -Z + OUT, -0.06, *LOW, IN, [way(-2.4, G)]),
    ("x", -0.60, 0.06, X - OUT, *LOW, IN, [way(2.05, G)]),
    # Upper floor
    ("z", 0.90, -Z + OUT, Z - OUT, *HIGH, IN, [way(1.6, U), way(-0.85, U)]),
    ("x", 0.30, -X + OUT, 0.84, *HIGH, IN, []),
    ("x", -1.50, 0.96, X - OUT, *HIGH, IN, [way(1.75, U, 0.82), way(3.55, U, 0.82)]),
    ("z", 2.90, -Z + OUT, -1.56, *HIGH, IN, []),
    ("x", 2.86, 0.96, X - OUT, *HIGH, IN, [way(2.2, U)]),
]
PAPER = {  # color of the walls of each room, and of the band under the chair rail
    "living": (0xD9CDAF, 0xD9CDAF), "hall": (0xC8BE9C, 0xEDE9DE), "dining": (0x7E9088, 0xEDE9DE), "kitchen": (0xEBDFBE, 0xE6EBE6),
    "main": (0xC4CFD8, 0xC4CFD8), "second": (0xD8C2B6, 0xD8C2B6), "bath": (0xE4ECE8, 0xF4F6F4), "kid": (0xC8D8BC, 0xC8D8BC), "nursery": (0xEADFA8, 0xEADFA8), "landing": (0xC8BE9C, 0xEDE9DE),
}


def room(p):
    x, y, z = p
    if y < CEIL + 0.1:
        if z > 0 and x < 0.90:
            return "living"
        if x < 0 and z <= 0:
            return "dining"
        return "kitchen" if z < -0.60 else "hall"
    if x < 0.90:
        return "main" if z > 0.30 else "second"
    if z < -1.50:
        return "bath" if x < 2.90 else "kid"
    return "nursery" if z > 2.86 else "landing"


def paper(p, n):
    q = V(p) + V(n) * 0.09
    if abs(q.x) > X - 0.02 or abs(q.z) > Z - 0.02:
        return SIDING
    r = room(q)
    base = G if p.y < CEIL + 0.1 else U
    if abs(n.y) > 0.5:
        return TRIM
    if p.y - base < 0.15:
        return TRIM
    c = srgb(PAPER[r][1] if p.y - base < 0.92 else PAPER[r][0])
    if r in ("main", "nursery", "dining"):  # stripes of the paper
        u = p.x if abs(n.z) > 0.5 else p.z
        if p.y - base > 0.92 or r != "dining":
            c = mix(c, (1, 1, 1), 0.16 if int(math.floor(u / 0.16)) % 2 else 0.0)
    return c


def pieces_of(a, b, lo, hi, holes):
    """Rectangles left around the holes."""
    cuts = sorted({a, b, *(h[0] for h in holes), *(h[1] for h in holes)})
    for u0, u1 in zip(cuts, cuts[1:]):
        m = (u0 + u1) / 2
        inside = sorted((h[2], h[3]) for h in holes if h[0] < m < h[1])
        y = lo
        for v0, v1 in inside:
            if v0 > y + 1e-4:
                yield u0, u1, y, v0
            y = max(y, v1)
        if y < hi - 1e-4:
            yield u0, u1, y, hi


def block(axis, c, t, u0, u1, y0, y1):
    size, mid = (u1 - u0, y1 - y0, t), ((u0 + u1) / 2, (y0 + y1) / 2, c)
    return box(size, mid) if axis == "x" else box((t, size[1], size[0]), (c, mid[1], mid[0]))


for axis, c, a, b, lo, hi, t, holes in walls:
    floors = [(lo, hi)] if t == IN else [(lo, CEIL), (CEIL, U), (U, hi)]
    for y0, y1 in floors:
        for u0, u1, v0, v1 in pieces_of(a, b, y0, y1, [h for h in holes if h[2] < y1 and h[3] > y0]):
            bm = block(axis, c, t, u0, u1, v0, v1)
            base = G if v0 < CEIL else U
            for level in (base + 0.15, base + 0.92):
                for d in (-0.002, 0.002):
                    if v0 < level < v1:
                        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, level + d, 0), plane_no=(0, 1, 0))
            striped = {"x": "x", "z": "z"}[axis]
            r = room(V((0, base + 1, c + 0.3)) if axis == "x" else V((c + 0.3, base + 1, 0)))
            dice(bm, 0.42)
            put(bm, node="Rooms", paint=paper, ao=0.3)
            p0, p1 = ((u0, v0, c - t / 2), (u1, v1, c + t / 2)) if axis == "x" else ((c - t / 2, v0, u0), (c + t / 2, v1, u1))
            kit.solid(p0, p1)
    # Skirting, chair rail and frame of the holes
    for side in (-1, 1):
        d = c + side * (t / 2 + 0.012)
        if t == OUT and side == (1 if c > 0 else -1):
            continue
        for base, top in ((G, CEIL), (U, TOP)):
            if not (lo <= base + 0.1 and hi >= top - 0.1):
                continue
            here = [h for h in holes if base - 0.1 <= h[2] < top]
            for u0, u1, v0, v1 in pieces_of(a, b, base, base + 0.15, here):
                put(block(axis, d, 0.024, u0, u1, v0, v1), TRIM, node="Rooms")
            for u0, u1, v0, v1 in pieces_of(a, b, top - 0.10, top, here):
                put(block(axis, c + side * (t / 2 + 0.03), 0.06, u0, u1, v0, v1), TRIM, node="Rooms")
            for h in here:
                for q in ((h[0] - 0.10, h[0], h[2] - (0 if h[2] < base + 0.1 else 0.10), h[3] + 0.12), (h[1], h[1] + 0.10, h[2] - (0 if h[2] < base + 0.1 else 0.10), h[3] + 0.12), (h[0] - 0.13, h[1] + 0.13, h[3], h[3] + 0.13)):
                    put(block(axis, d, 0.034, *q), TRIM, node="Rooms")
                if h[2] > base + 0.1:
                    put(block(axis, c + side * (t / 2 + 0.03), 0.075, h[0] - 0.13, h[1] + 0.13, h[2] - 0.035, h[2]), TRIM, node="Rooms")
                    put(block(axis, d, 0.034, h[0] - 0.10, h[1] + 0.10, h[2] - 0.13, h[2] - 0.035), TRIM, node="Rooms")

# --- Clapboard, corners and frames outside
for axis, c, a, b, lo, hi, t, holes in walls[:4]:
    s = 1 if c > 0 else -1
    face = c + s * t / 2
    a, b = (-X, X) if axis == "x" else (-Z, Z)
    n_, H = 50, 0.114
    bm = bmesh.new()

    def P(u, y, d):
        return (u, y, face + s * d) if axis == "x" else (face + s * d, y, u)

    grown_ = [(h[0] - 0.11, h[1] + 0.11, h[2] - 0.12, h[3] + 0.14) for h in holes]
    for k in range(n_):
        y0, y1 = G - 0.05 + k * H, G - 0.05 + (k + 1) * H
        if y1 > TOP + 0.12:
            break
        for u0, u1, *_ in pieces_of(a, b, y0, y1, [h for h in grown_ if h[2] < y1 - 0.03 and h[3] > y0 + 0.03]):
            m = max(1, int((u1 - u0) / 0.9))
            for i in range(m):
                q0, q1 = u0 + (u1 - u0) * i / m, u0 + (u1 - u0) * (i + 1) / m
                f = [bm.verts.new(P(*p)) for p in ((q0, y0, 0.026), (q1, y0, 0.026), (q1, y1, 0.006), (q0, y1, 0.006))]
                bm.faces.new(f)
                g = [bm.verts.new(P(*p)) for p in ((q0, y0, 0.002), (q1, y0, 0.002), (q1, y0, 0.026), (q0, y0, 0.026))]
                bm.faces.new(g)
    want = V((0, 0, s)) if axis == "x" else V((s, 0, 0))
    bm.normal_update()
    bmesh.ops.reverse_faces(bm, faces=[f for f in bm.faces if (f.normal.dot(want) if abs(f.normal.y) < 0.7 else -f.normal.y) < 0])
    put(bm, mat="wood", node="Walls", paint=lambda p, n: mix(SIDING, srgb(0x5E6A70), 0.20 * noise(V((p.x * 0.3, p.y * 9, p.z * 0.3)), 1.0) + max(0, 1.2 - p.y) * 0.25), smooth=10)
    for h in holes:
        d = face + s * 0.022
        low_ = h[2] if h[2] < G + 0.1 else h[2] - 0.02
        for q in ((h[0] - 0.11, h[0], low_, h[3]), (h[1], h[1] + 0.11, low_, h[3]), (h[0] - 0.14, h[1] + 0.14, h[3], h[3] + 0.15)):
            put(block(axis, d, 0.044, *q), TRIM, node="Walls")
        put(block(axis, face + s * 0.05, 0.10, h[0] - 0.16, h[1] + 0.16, h[3] + 0.15, h[3] + 0.18), TRIM, node="Walls")
        if h[2] > G + 0.1:
            put(block(axis, face + s * 0.045, 0.09, h[0] - 0.15, h[1] + 0.15, h[2] - 0.06, h[2] - 0.0), TRIM, node="Walls")
for sx in (-1, 1):
    for sz in (-1, 1):
        put(box((0.17, TOP - G + 0.15, 0.17), (sx * (X - 0.045), (TOP + G) / 2 + 0.03, sz * (Z - 0.045))), TRIM, node="Walls")

# --- Windows: the frame and two sashes, with one pane each
def sash(name, w, h):
    f, d = 0.045, 0.034
    parts = [box((w, f, d), (0, f / 2, 0)), box((w, f, d), (0, h - f / 2, 0)), box((f, h, d), (-w / 2 + f / 2, h / 2, 0)), box((f, h, d), (w / 2 - f / 2, h / 2, 0))]
    p = Piece(join(*parts), color=TRIM, node=kit.node(name), smooth=20)
    coach.pieces.append(p)
    g = bmesh.new()
    g.faces.new([g.verts.new(q) for q in ((-w / 2 + f, f, 0), (w / 2 - f, f, 0), (w / 2 - f, h - f, 0), (-w / 2 + f, h - f, 0))])
    g.normal_update()
    b = g.copy()
    for v in b.verts:
        v.co.z -= 0.004
    bmesh.ops.reverse_faces(b, faces=b.faces)
    coach.pieces.append(Piece(join(g, b), color=TINT, mat="resin", node=kit.node(name + "Pane"), ao=0))


sizes, count = {}, 0
for axis, c, a, b, lo, hi, t, holes in walls[:4]:
    for h in holes:
        if h[2] < G + 0.1:
            continue
        w, tall = round(h[1] - h[0], 3), round(h[3] - h[2], 3)
        if (w, tall) not in sizes:
            sizes[(w, tall)] = f"Sash{len(sizes)}"
            # Baked far from the house, so that nothing shades it
            sash(sizes[(w, tall)], w, tall / 2 + 0.02)
        name, yaw = sizes[(w, tall)], 0 if axis == "x" else 90
        for k in (0, 1):
            off = (0.018 if k == 0 else -0.018) * (1 if c > 0 else -1) * -1
            mid = (h[0] + h[1]) / 2
            y = h[2] + k * (tall / 2 - 0.02)
            place = (mid, y, c + off) if axis == "x" else (c + off, y, mid)
            place = " ".join(f"{v:.3f}" for v in place)
            kit.lines.append(f"piece {name} {place} {yaw}")
            kit.lines.append(f"pane W{count} - {name}Pane {place} {yaw}")
            count += 1


# --- Doors
def leaf(name, w, h, color, glass=None, panels=((0.12, 0.88, 0.10, 0.42), (0.12, 0.88, 0.50, 0.92)), split=True):
    """A door whose hinge is at its origin; it goes to +X."""
    bm = box((w, h, 0.042), (w / 2, h / 2, 0))
    cells = []
    for u0, u1, v0, v1 in panels:
        cells += [(u0, (u0 + u1) / 2 - 0.04, v0, v1), ((u0 + u1) / 2 + 0.04, u1, v0, v1)] if split else [(u0, u1, v0, v1)]
    if glass:
        u0, u1, v0, v1 = glass
        bm = boolean(bm, box(((u1 - u0) * w, (v1 - v0) * h, 0.2), ((u0 + u1) / 2 * w, (v0 + v1) / 2 * h, 0)))
    node = kit.node(name)
    for s in (-1, 1):
        for u0, u1, v0, v1 in cells:
            bm = boolean(bm, box(((u1 - u0) * w, (v1 - v0) * h, 0.02), ((u0 + u1) / 2 * w, (v0 + v1) / 2 * h, s * 0.021)))
            coach.pieces.append(Piece(bevel(box(((u1 - u0) * w - 0.05, (v1 - v0) * h - 0.05, 0.012), ((u0 + u1) / 2 * w, (v0 + v1) / 2 * h, s * 0.014)), 0.005, 1), color=color, node=node, mat="wood"))
        coach.pieces.append(Piece(rod((w - 0.07, 1.0, s * 0.02), (w - 0.07, 1.0, s * 0.065), 0.011, 10), color=BRASS, mat="gunmetal.chrome", node=node))
        coach.pieces.append(Piece(lathe([(0, 0.015), (0.008, 0.028), (0.024, 0.030), (0.036, 0.018), (0.038, 0)], (w - 0.07, 1.0, s * 0.055), (w - 0.07, 1.0, s * 0.2), 16), color=BRASS, mat="gunmetal.chrome", node=node))
        coach.pieces.append(Piece(box((0.045, 0.17, 0.006), (w - 0.07, 0.98, s * 0.024)), color=BRASS, mat="gunmetal.chrome", node=node))
    coach.pieces.append(Piece(bm, color=color, node=node, mat="wood", smooth=20))
    if glass:
        u0, u1, v0, v1 = glass
        g = bmesh.new()
        g.faces.new([g.verts.new(q) for q in ((u0 * w, v0 * h, 0), (u1 * w, v0 * h, 0), (u1 * w, v1 * h, 0), (u0 * w, v1 * h, 0))])
        g.normal_update()
        b = g.copy()
        for v in b.verts:
            v.co.z -= 0.004
        bmesh.ops.reverse_faces(b, faces=b.faces)
        coach.pieces.append(Piece(join(g, b), color=TINT, mat="resin", node=kit.node(name + "Pane"), ao=0))


leaf("FrontDoor", 1.04, 2.14, srgb(0x5A1F1A), (0.18, 0.82, 0.42, 0.92), ((0.14, 0.86, 0.07, 0.34),))
leaf("BackDoor", 0.90, 2.08, srgb(0x3E5A4C), (0.18, 0.82, 0.48, 0.92), ((0.14, 0.86, 0.08, 0.40),))
leaf("InnerDoor", 0.90, 2.08, srgb(0x7A4A28))
leaf("NarrowDoor", 0.80, 2.08, srgb(0x7A4A28))


def door(name, mesh, x, y, z, yaw, swing, pane=False):
    kit.lines.append(f"part {name} {x:g} {y:g} {z:g} 0 1 0 {swing:g} {mesh} {yaw:g}")
    if pane:
        kit.lines.append(f"pane {name}Glass {name} {mesh}Pane 0 0 0 0")
    w = {"FrontDoor": 1.04, "NarrowDoor": 0.80}.get(mesh, 0.90)
    d = {0: (1, 0), 90: (0, -1), 180: (-1, 0), 270: (0, 1)}[yaw % 360]
    e = (x + d[0] * w, z + d[1] * w)
    kit.solid((min(x, e[0]) - 0.03, y, min(z, e[1]) - 0.03), (max(x, e[0]) + 0.03, y + 2.08, max(z, e[1]) + 0.03), name)


door("Front", "FrontDoor", 1.53, G + 0.01, Z - 0.10, 0, 100, True)
door("Back", "BackDoor", 4.50, G + 0.01, -Z + 0.10, 180, 100, True)
door("Kitchen", "InnerDoor", 1.60, G + 0.01, -0.60, 0, 95)
door("Dining", "InnerDoor", 0.0, G + 0.01, -1.95, 90, 95)
door("Main", "InnerDoor", 0.90, U + 0.01, 2.05, 90, -95)
door("Second", "InnerDoor", 0.90, U + 0.01, -0.40, 90, -95)
door("Bath", "NarrowDoor", 1.35, U + 0.01, -1.50, 0, 95)
door("Kid", "NarrowDoor", 3.95, U + 0.01, -1.50, 180, -95)
door("Nursery", "InnerDoor", 1.75, U + 0.01, 2.86, 0, -95)


# --- Floors and ceilings
def boards(x0, x1, z0, z1, y, color, node, wide=0.11, along="x"):
    """Planks, with their joints."""
    bm = bmesh.new()
    tone = bm.verts.layers.float_color.new("c")
    a0, a1, b0, b1 = (x0, x1, z0, z1) if along == "x" else (z0, z1, x0, x1)
    b = b0
    while b < b1 - 1e-4:
        e = min(b + wide, b1)
        u = a0
        while u < a1 - 1e-4:
            v = min(u + float(rng.uniform(0.8, 1.9)), a1)
            if a1 - v < 0.3:
                v = a1
            k = float(rng.uniform(0.80, 1.08))
            pts = [(u + 0.002, b + 0.0015), (v - 0.002, b + 0.0015), (v - 0.002, e - 0.0015), (u + 0.002, e - 0.0015)]
            vs = [bm.verts.new((p[0], y, p[1]) if along == "x" else (p[1], y, p[0])) for p in pts]
            for w in vs:
                w[tone] = (color[0] * k, color[1] * k, color[2] * k, 1)
            f = bm.faces.new(vs)
            f.normal_update()
            if f.normal.y < 0:
                f.normal_flip()
            u = v
        b = e
    spots = {tuple(round(q, 4) for q in v.co): tuple(v[tone][:3]) for v in bm.verts}
    put(bm, node=node, mat="wood", paint=lambda p, n: spots.get(tuple(round(q, 4) for q in p), color))
    under = box((x1 - x0, 0.01, z1 - z0), ((x0 + x1) / 2, y - 0.008, (z0 + z1) / 2))
    put(under, mix(color, (0, 0, 0), 0.75), node=node)


def tiles(x0, x1, z0, z1, y, a, b, size, node):
    for color, odd in ((a, 0), (b, 1)):
        bm = bmesh.new()
        nx, nz = round((x1 - x0) / size), round((z1 - z0) / size)
        for i in range(nx):
            for j in range(nz):
                if (i + j) % 2 == odd:
                    q = [(x0 + (x1 - x0) * (i + p) / nx, y, z0 + (z1 - z0) * (j + r) / nz) for p, r in ((0, 0), (0, 1), (1, 1), (1, 0))]
                    bm.faces.new([bm.verts.new(p) for p in q])
        bm.normal_update()
        put(bm, color, "plain.gloss", node)


XI, ZI = X - OUT, Z - OUT
boards(-XI, 0.90, 0.0, ZI, G, OAK, "Rooms")
boards(-XI, 0.0, -ZI, 0.0, G, OAK, "Rooms")
boards(0.90, XI, 0.0, ZI, G, OAK, "Rooms", along="z")
boards(0.0, XI, -0.60, 0.0, G, OAK, "Rooms", along="z")
tiles(0.0, XI, -ZI, -0.60, G, srgb(0x2E3A3A), srgb(0xE4DFCE), 0.31, "Rooms")
STAIR = (3.80, XI, -0.40, 3.60)  # x0, x1, end, start
WELL = (3.80, XI, -0.40, 2.80)
boards(-XI, 0.90, -ZI, ZI, U, PINE, "Upstairs", 0.13)
boards(0.90, WELL[0], -1.50, ZI, U, PINE, "Upstairs", 0.13)
boards(WELL[0], XI, -1.50, WELL[2], U, PINE, "Upstairs", 0.13)
boards(WELL[0], XI, WELL[3], ZI, U, PINE, "Upstairs", 0.13)
boards(2.90, XI, -ZI, -1.50, U, PINE, "Upstairs", 0.13)
tiles(0.90, 2.90, -ZI, -1.50, U, srgb(0xEDEFEA), srgb(0x2F4F55), 0.20, "Upstairs")
for x0, x1, z0, z1 in ((-XI, WELL[0], -ZI, ZI), (WELL[0], XI, -ZI, WELL[2]), (WELL[0], XI, WELL[3], ZI)):
    put(dice(box((x1 - x0, U - CEIL - 0.02, z1 - z0), ((x0 + x1) / 2, (U + CEIL) / 2 - 0.01, (z0 + z1) / 2)), 0.6), srgb(0xEDEAE0), node="Rooms")
    kit.solid((x0, CEIL, z0), (x1, U, z1))
    kit.floor(x0, z0, x1, z1, U)
put(dice(box((2 * XI, 0.10, 2 * ZI), (0, TOP + 0.05, 0)), 0.6), srgb(0xEDEAE0), node="Upstairs")
kit.solid((-X, TOP, -Z), (X, TOP + 0.25, Z))
kit.floor(-X, -Z, X, Z, G)

# --- Stairs with their rail
x0, x1, zb, za = STAIR
N = 16
rise, run = (U - G) / N, (za - zb) / N
for k in range(N):
    z1 = za - k * run
    y1 = G + (k + 1) * rise
    put(box((x1 - x0 - 0.06, rise, 0.02), ((x0 + x1) / 2 + 0.03, y1 - rise / 2 - 0.02, z1 - 0.01)), TRIM, node="Things")
    if k < N - 1:
        put(bevel(box((x1 - x0 + 0.02, 0.036, run + 0.035), ((x0 + x1) / 2 - 0.01, y1 - 0.018, z1 - run / 2 + 0.012)), 0.008, 2), WALNUT, "wood", "Things")
        put(box((0.62, 0.008, run + 0.01), ((x0 + x1) / 2, y1 + 0.004, z1 - run / 2 + 0.004)), srgb(0x6E1F22), "cloth", "Things")
    put(box((0.62, rise, 0.008), ((x0 + x1) / 2, y1 - rise / 2, z1 + 0.002)), srgb(0x6E1F22), "cloth", "Things")
side = prism([(za, G), *[q for k in range(N) for q in ((za - k * run, G + (k + 1) * rise - 0.03), (za - (k + 1) * run, G + (k + 1) * rise - 0.03))], (zb, G)], "side", x0 + 0.0, x0 + 0.05)
put(side, TRIM, node="Things")
for k in range(4):  # panels under the stairs
    z = za - 0.75 - k * 0.80
    h = (za - z) / (za - zb) * (U - G) - 0.45
    if h > 0.35:
        put(box((0.012, h, 0.62), (x0 - 0.004, G + 0.14 + h / 2, z - 0.35)), srgb(0xE0DCD0), node="Things")


def rail(points, y_rail=0.90, node="Things", gap=0.115, wood=WALNUT, white=TRIM):
    """Handrail and balusters between points of the floor."""
    for p, q in zip(points, points[1:]):
        p, q = V(p), V(q)
        up = V((0, y_rail, 0))
        put(tube([p + up, q + up], 0.032, 8, 1.0), wood, "wood", node)
        n = max(1, int((q - p).length / gap))
        for i in range(n):
            b = p.lerp(q, (i + 0.5) / n)
            put(lathe([(0, 0.016), (0.10, 0.016), (0.16, 0.024), (0.24, 0.014), (0.50, 0.018), (0.72, 0.012), (y_rail, 0.012)], b, b + V((0, 2, 0)), 6, False), white, node=node)


def newel(p, h=1.12, node="Things"):
    put(bevel(box((0.105, h, 0.105), (p[0], p[1] + h / 2, p[2])), 0.01, 1), WALNUT, "wood", node)
    put(lathe([(0, 0.03), (0.02, 0.055), (0.07, 0.065), (0.12, 0.045), (0.135, 0)], (p[0], p[1] + h, p[2]), (p[0], p[1] + h + 1, p[2]), 14), WALNUT, "wood", node)


rail([(x0 + 0.03, G + rise, za - 0.05), (x0 + 0.03, U, zb + 0.10)], gap=0.125)
newel((x0 + 0.03, G, za + 0.03), 1.20)
rail([(x0 - 0.02, U, zb), (x0 - 0.02, U, WELL[3])])
newel((x0 - 0.02, U, zb - 0.02))
kit.solid((x0 - 0.05, U, zb), (x0 + 0.01, U + 0.95, WELL[3]))
kit.floor(x0, zb, x1, za, U, G)
for k in range(4):  # what is under the stairs is closed
    a, b = za - k * 1.0, za - (k + 1) * 1.0
    kit.solid((x0, G, b), (x0 + 0.05, G + (za - a) / (za - zb) * (U - G) + 0.75, a))
put(prism([(WELL[2], CEIL - 0.0), (WELL[3], CEIL - 0.0), (WELL[3], U), (WELL[2], U)], "side", x0 - 0.10, x0 - 0.0), TRIM, node="Things")

# --- Outside: base, porch, roofs, chimney
def rough_wall(size, mid, node="-"):
    """Blocks of stone in rows, over the four sides of a box."""
    put(box((size[0] - 0.05, size[1], size[2] - 0.05), mid), srgb(0x6B655A), "stone", node)
    rows = max(1, round(size[1] / 0.20))
    for axis in (0, 2):
        for s in (-1, 1):
            length = size[axis]
            for r in range(rows):
                u = -length / 2
                while u < length / 2 - 1e-3:
                    v = min(u + float(rng.uniform(0.28, 0.55)), length / 2)
                    if length / 2 - v < 0.16:
                        v = length / 2
                    h = size[1] / rows
                    c = V(mid)
                    c.y += -size[1] / 2 + (r + 0.5) * h
                    c[axis] += (u + v) / 2
                    c[2 - axis] += s * (size[2 - axis] / 2 - 0.03)
                    d = [0.0, h - 0.016, 0.0]
                    d[axis], d[2 - axis] = v - u - 0.016, 0.07 + float(rng.uniform(0, 0.02))
                    t = float(rng.uniform(0.72, 1.08))
                    put(bevel(box(d, c), 0.012, 1), tuple(x * t for x in STONE), "stone", node)
                    u = v


rough_wall((2 * X, G - 0.03, 2 * Z), (0, (G - 0.03) / 2, 0))
PZ = 7.10
rough_wall((2 * X, G - 0.12, PZ - Z), (0, (G - 0.12) / 2, (PZ + Z) / 2 + 0.02))
boards(-X - 0.05, X + 0.05, Z, PZ + 0.10, G - 0.02, srgb(0x7C8288), "-", 0.10, along="z")
put(box((2 * X + 0.12, 0.08, PZ - Z + 0.12), (0, G - 0.075, (PZ + Z) / 2 + 0.05)), TRIM)
kit.floor(-X, Z, X, PZ + 0.10, G - 0.02)
kit.solid((-X, 0, Z), (X, G - 0.03, PZ))
kit.solid((-X, 0, -Z), (X, G - 0.03, Z))
STEPS = (1.15, 2.95)
for k in range(3):
    h = (G - 0.02) * (3 - k) / 4
    put(bevel(box((STEPS[1] - STEPS[0], h, 0.34), ((STEPS[0] + STEPS[1]) / 2, h / 2, PZ + 0.27 + k * 0.32)), 0.012, 1), srgb(0x9A978F), "concrete")
kit.floor(STEPS[0], PZ + 0.10, STEPS[1], PZ + 1.18, G - 0.02, 0.0)
for x in STEPS:
    put(bevel(box((0.09, 1.0, 0.09), (x, 0.5, PZ + 1.10)), 0.008, 1), TRIM)
    rail([(x, G * 0.95, PZ + 0.12), (x, 0.06, PZ + 1.08)], 0.86, "-", 0.13, TRIM)
BEAM = 2.95
for x in (-4.72, -1.55, STEPS[0] - 0.12, STEPS[1] + 0.12, 4.72):  # piers of stone with pairs of columns
    pier = x in (-4.72, 4.72, -1.55, STEPS[0] - 0.12, STEPS[1] + 0.12)
    rough_wall((0.52, 0.86, 0.42), (x, G + 0.41, PZ - 0.16))
    put(box((0.60, 0.06, 0.50), (x, G + 0.87, PZ - 0.16)), srgb(0xC9C2B2), "stone")
    kit.solid((x - 0.27, G, PZ - 0.38), (x + 0.27, BEAM, PZ + 0.06))
    for d in (-0.135, 0.135):
        put(lathe([(0, 0.115), (0.05, 0.115), (0.07, 0.092), (0.10, 0.090), (0.75, 0.090), (1.32, 0.074), (1.34, 0.095), (1.38, 0.105), (BEAM - G - 0.90, 0.105)], (x + d, G + 0.90, PZ - 0.16), (x + d, 9, PZ - 0.16), 16), TRIM)
for a, b in ((-4.45, -1.82), (-1.28, STEPS[0] - 0.40), (STEPS[1] + 0.40, 4.45)):
    if b - a > 0.3:
        rail([(a, G, PZ - 0.16), (b, G, PZ - 0.16)], 0.80, "-", 0.13, TRIM)
        kit.solid((a, G, PZ - 0.20), (b, G + 0.82, PZ - 0.12))
for s in (-1, 1):
    rail([(s * 4.75, G, Z + 0.05), (s * 4.75, G, PZ - 0.40)], 0.80, "-", 0.13, TRIM)
    kit.solid((min(s * 4.70, s * 4.80), G, Z), (max(s * 4.70, s * 4.80), G + 0.82, PZ - 0.3))
put(box((2 * X, 0.26, 0.30), (0, BEAM + 0.10, PZ - 0.16)), TRIM)
for s in (-1, 1):
    put(box((0.26, 0.26, PZ - Z), (s * (X - 0.13), BEAM + 0.10, (PZ + Z) / 2)), TRIM)
put(dice(box((2 * X + 0.6, 0.05, PZ - Z + 0.45), (0, BEAM + 0.25, (PZ + Z) / 2 + 0.16)), 0.8), srgb(0xD8E2E2))


def shingled(corners, base=SLATE, row=0.16, node="Roof"):
    """A slope of the roof: corners of the eave (left, right) and of the top (right, left), in rows that overlap."""
    a, b, c, d = map(V, corners)
    n = (b - a).cross((d + c) / 2 - (a + b) / 2).normalized()
    if n.y < 0:
        n = -n
    height = ((c + d) / 2 - (a + b) / 2).length
    rows = max(1, int(height / row))
    bm = bmesh.new()
    tones = {}
    for r in range(rows):
        t0, t1 = r / rows, (r + 1) / rows
        l0, r0, l1, r1 = a.lerp(d, t0), b.lerp(c, t0), a.lerp(d, t1), b.lerp(c, t1)
        w = (r0 - l0).length
        m = max(1, int(w / 0.34))
        for i in range(m):
            f0, f1 = i / m, (i + 1) / m
            q = [l0.lerp(r0, f0) + n * 0.030, l0.lerp(r0, f1) + n * 0.030, l1.lerp(r1, f1) + n * 0.008, l1.lerp(r1, f0) + n * 0.008]
            if (q[2] - q[3]).length < 1e-3:
                q = q[:3]
            vs = [bm.verts.new(p) for p in q]
            k = float(rng.uniform(0.72, 1.18))
            for p in q:
                tones[tuple(round(e, 4) for e in p)] = k
            f = bm.faces.new(vs)
            f.normal_update()
            if f.normal.dot(n) < 0:
                f.normal_flip()
        e = [l0 + n * 0.030, r0 + n * 0.030, r0, l0]
        f = bm.faces.new([bm.verts.new(p) for p in e])
        f.normal_update()
        if f.normal.dot((a + b) / 2 - (c + d) / 2) < 0:
            f.normal_flip()
    deck = bmesh.new()  # the boards under them
    f = deck.faces.new([deck.verts.new(p - n * 0.004) for p in ((a, b, c, d) if (c - d).length > 1e-3 else (a, b, c))])
    f.normal_update()
    if f.normal.dot(n) < 0:
        f.normal_flip()
    put(dice(deck, 1.0), mix(base, (0, 0, 0), 0.4), "stone", node)
    put(bm, node=node, mat="stone", smooth=5, paint=lambda p, n: tuple(x * tones.get(tuple(round(e, 4) for e in p), 1.0) for x in base))


def hip(x, z0, z1, y, top, ridge, over=0.62):
    """Roof of four slopes over a rectangle."""
    xa, za_, zb_ = x + over, z0 - over, z1 + over
    zm = (za_ + zb_) / 2
    r0, r1 = V((-ridge, top, zm)), V((ridge, top, zm))
    e = [V((-xa, y, zb_)), V((xa, y, zb_)), V((xa, y, za_)), V((-xa, y, za_))]
    shingled((e[0], e[1], r1, r0))
    shingled((e[2], e[3], r0, r1))
    shingled((e[1], e[2], r1, r1))
    shingled((e[3], e[0], r0, r0))
    for p, q in ((e[0], r0), (e[1], r1), (e[2], r1), (e[3], r0), (r0, r1)):
        put(tube([p + V((0, 0.03, 0)), q + V((0, 0.03, 0))], 0.055, 6), mix(SLATE, (0, 0, 0), 0.3), "stone")
    put(dice(box((2 * xa, 0.03, zb_ - za_), (0, y - 0.02, zm)), 1.0), TRIM)
    for a, b in zip(e, e[1:] + e[:1]):  # fascia and gutter
        d = (b - a).normalized()
        o = d.cross(V((0, 1, 0)))
        o = o if o.dot(a + b - V((0, 2 * y, 2 * zm))) > 0 else -o
        q = tube([a + V((0, -0.05, 0)) + o * 0.05, b + V((0, -0.05, 0)) + o * 0.05], 0.06, 8)
        put(q, TRIM)


EAVE, PEAK = TOP + 0.30, 9.55
hip(X, -Z, Z, EAVE, PEAK, 1.1)
# Porch: three slopes against the wall
py, pt = BEAM + 0.30, BEAM + 1.15
e0, e1, w0, w1 = V((-X - 0.45, py, PZ + 0.42)), V((X + 0.45, py, PZ + 0.42)), V((-X - 0.45, py, Z)), V((X + 0.45, py, Z))
t0, t1 = V((-X + 1.3, pt, Z + 0.02)), V((X - 1.3, pt, Z + 0.02))
shingled((e0, e1, t1, t0))
shingled((e1, w1, t1, t1))
shingled((w0, e0, t0, t0))
for a, b in ((e0, e1), (e1, w1), (w0, e0)):
    put(tube([a + V((0, -0.05, 0)), b + V((0, -0.05, 0))], 0.06, 8), TRIM)
for a, b in ((e0, t0), (e1, t1)):
    put(tube([a + V((0, 0.03, 0)), b + V((0, 0.03, 0))], 0.05, 6), mix(SLATE, (0, 0, 0), 0.3), "stone")


def dormer(turn):
    """A small house on the roof, with its window; it looks to +Z before turning."""
    m = rot("y", turn)
    zf, zb2 = (3.55, 0.8)
    if turn % 180:
        zf += 0.5
    w, y0, y1 = 1.05, EAVE + 0.75, EAVE + 1.75
    n = len(coach.pieces)
    for k in range(9):
        y = y0 + k * 0.114
        for s in (-1, 1):
            put(box((0.02, 0.112, zf - zb2), (s * (w + 0.004 * 1), y + 0.057, (zf + zb2) / 2)), SIDING, "wood")
        for a, b in ((-w, -0.62), (0.62, w)):
            put(box((b - a, 0.112, 0.02), ((a + b) / 2, y + 0.057, zf)), SIDING, "wood")
    put(box((1.36, 0.10, 0.08), (0, y0 + 0.05, zf + 0.02)), TRIM)
    put(box((1.36, 0.10, 0.08), (0, y1 - 0.07, zf + 0.02)), TRIM)
    for x in (-0.64, 0.0, 0.64):
        put(box((0.08, y1 - y0, 0.08), (x, (y0 + y1) / 2, zf + 0.02)), TRIM)
    put(box((1.2, 0.86, 0.02), (0, y0 + 0.5, zf - 0.06)), srgb(0x0D1216), "resin.glass")
    for s in (-1, 1):
        put(box((0.10, y1 - y0, 0.10), (s * w, (y0 + y1) / 2, zf)), TRIM)
    o = 0.36
    e = [V((-w - o, y1, zf + o)), V((w + o, y1, zf + o)), V((w + o, y1, 0.3)), V((-w - o, y1, 0.3))]
    r = V((0, y1 + 0.62, zf - 0.75)), V((0, y1 + 0.62, 0.3))
    shingled((e[0], e[1], r[0], r[0]))
    shingled((e[1], e[2], r[1], r[0]))
    shingled((e[3], e[0], r[0], r[1]))
    put(box((2 * (w + o), 0.05, zf + o - 0.3), (0, y1 - 0.03, (zf + o + 0.3) / 2)), TRIM)
    for p in coach.pieces[n:]:
        old = p.paint
        p.bm.transform(m)
        if old:
            back = m.inverted()
            p.paint = lambda q, nn, old=old, back=back: old(back @ q, nn)


for turn in (0, 90, -90):
    dormer(turn)


def bricks(size, mid, node="Roof", color=BRICK):
    """A wall of bricks: rows with their joints, on every side."""
    put(box((size[0] - 0.016, size[1], size[2] - 0.016), mid), srgb(0x9C948A), "stone", node)
    rows = round(size[1] / 0.075)
    h = size[1] / rows
    for r in range(rows):
        y = mid[1] - size[1] / 2 + (r + 0.5) * h
        for axis in (0, 2):
            n = max(1, round(size[axis] / 0.215))
            w = size[axis] / n
            for s in (-1, 1):
                bm = bmesh.new()
                edges = [-size[axis] / 2] + [-size[axis] / 2 + w * (i + (0.5 if r % 2 else 1.0)) for i in range(n)] + [size[axis] / 2]
                for a, b in zip(edges, edges[1:]):
                    if b - a < 0.03:
                        continue
                    c = [mid[0], y, mid[2]]
                    c[axis] += (a + b) / 2
                    c[2 - axis] += s * size[2 - axis] / 2
                    d = [0, h - 0.012, 0]
                    d[axis] = b - a - 0.012
                    f = [V(c) + V([d[0] / 2 * i, d[1] / 2 * j, d[2] / 2 * i]) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
                    face = bm.faces.new([bm.verts.new(p) for p in f])
                    face.normal_update()
                    o = V((0, 0, 0))
                    o[2 - axis] = s
                    if face.normal.dot(o) < 0:
                        face.normal_flip()
                k = float(rng.uniform(0.75, 1.15))
                put(bm, mat="stone", node=node, paint=lambda p, n, k=k: tuple(q * k * (1 + 0.5 * noise(V(p) * 4.0 + V((0, 7 * k, 0)), 1.0)) for q in color))


# Fireplace of the living room and its chimney
FZ = 2.35
bricks((0.62, EAVE + 0.2, 1.35), (-X - 0.28, (EAVE + 0.2) / 2, FZ))
bricks((0.62, 3.9, 0.95), (-X - 0.28, EAVE + 0.2 + 1.95, FZ))
put(box((0.78, 0.12, 1.12), (-X - 0.28, EAVE + 4.10, FZ)), srgb(0xB0A898), "concrete")
for d in (-0.22, 0.22):
    put(rod((-X - 0.28, EAVE + 4.1, FZ + d), (-X - 0.28, EAVE + 4.45, FZ + d), 0.12, 14, 0.10), srgb(0xA0583C), "stone")
kit.solid((-X - 0.60, 0, FZ - 0.68), (-X, EAVE + 4, FZ + 0.68))
FX = -XI
for s in (-1, 1):
    bricks((0.46, 1.22, 0.42), (FX + 0.23, G + 0.61, FZ + s * 0.68), "Things")
bricks((0.46, 0.36, 0.94), (FX + 0.23, G + 1.04, FZ), "Things")
put(box((0.10, 0.90, 0.96), (FX + 0.03, G + 0.45, FZ)), srgb(0x14110F), "stone", "Things")
put(box((0.90, 0.05, 2.0), (FX + 0.45, G + 0.025, FZ)), srgb(0x5A5450), "stone", "Things")
put(bevel(box((0.58, 0.09, 2.08), (FX + 0.29, G + 1.28, FZ)), 0.012, 2), WALNUT, "wood", "Things")
bricks((0.36, CEIL - G - 1.33, 1.24), (FX + 0.18, (CEIL + G + 1.33) / 2, FZ), "Things")
for k, (z, a) in enumerate(((-0.16, 8), (0.02, -6), (0.15, 14), (-0.05, 80))):
    log = rod((0, 0, -0.27), (0, 0, 0.27), 0.055, 10)
    put(at(log, rot("y", a), (FX + 0.24, G + 0.14 + 0.09 * (k == 3), FZ + z * 0.6)), srgb(0x2A1A10), "wood", "Things")
for _ in range(16):
    p = (FX + 0.24 + float(rng.uniform(-0.12, 0.12)), G + 0.09 + float(rng.uniform(0, 0.06)), FZ + float(rng.uniform(-0.28, 0.28)))
    put(box((0.05, 0.03, 0.05), p, 0.01), srgb(0xFF7A1C), "resin.glow", "Things", ao=0)
kit.lamp((1.0, 0.50, 0.18), (FX + 0.65, G + 0.45, FZ), 4.0)
kit.solid((FX, G, FZ - 0.90), (FX + 0.50, CEIL, FZ + 0.90))


# --- Furniture
def leg(p, h, r=0.022, color=WALNUT, node="Things"):
    put(lathe([(0, r * 0.75), (h * 0.12, r), (h * 0.5, r * 1.25), (h * 0.8, r * 0.9), (h, r * 1.5)], p, V(p) + V((0, 5, 0)), 10), color, "wood", node)


def table(mid, w, d, h, node="Things", color=WALNUT, solid=True, thick=0.035):
    x, y, z = mid
    put(bevel(box((w, thick, d), (x, y + h - thick / 2, z)), 0.008, 2), color, "wood", node)
    put(box((w - 0.14, 0.08, d - 0.14), (x, y + h - thick - 0.04, z)), color, "wood", node)
    for i in (-1, 1):
        for j in (-1, 1):
            leg((x + i * (w / 2 - 0.07), y, z + j * (d / 2 - 0.07)), h - thick, 0.026, color, node)
    if solid:
        kit.solid((x - w / 2, y, z - d / 2), (x + w / 2, y + h, z + d / 2))


def chair(p, turn, node="Things", color=WALNUT, seat_=srgb(0x7A2E28)):
    m = Matrix.Translation(V(p)) @ rot("y", turn)
    parts = []
    for i in (-0.19, 0.19):
        parts.append(tube([(i, 0, 0.19), (i, 0.44, 0.18)], 0.018, 6))
        parts.append(tube([(i, 0, -0.21), (i, 0.44, -0.19), (i * 0.95, 0.98, -0.27)], 0.018, 6))
    for y in (0.62, 0.76, 0.90):
        parts.append(box((0.36, 0.055, 0.016), (0, y, -0.205 - (y - 0.44) * 0.14)))
    parts += [box((0.42, 0.035, 0.42), (0, 0.435, 0)), box((0.36, 0.018, 0.018), (0, 0.20, 0.185)), box((0.36, 0.018, 0.018), (0, 0.20, -0.20))]
    put(at(join(*parts), m), color, "wood", node)
    put(at(box((0.38, 0.05, 0.38), (0, 0.472, 0), 0.02, 2), m), seat_, "cloth", node)


def sofa(p, turn, wide, color, node="Things", pillows=()):
    m = Matrix.Translation(V(p)) @ rot("y", turn)
    n = max(1, round((wide - 0.44) / 0.62))
    w = (wide - 0.44) / n
    put(at(box((wide - 0.1, 0.24, 0.74), (0, 0.24, 0), 0.03, 2), m), color, "cloth", node)
    for i in range(n):
        x = -(wide - 0.44) / 2 + (i + 0.5) * w
        put(at(box((w - 0.012, 0.17, 0.62), (0, 0, 0), 0.05, 3), Matrix.Translation(V((x, 0.44, 0.06))), m), color, "cloth", node)
        put(at(box((w - 0.012, 0.46, 0.18), (0, 0, 0), 0.06, 3), Matrix.Translation(V((x, 0.70, -0.24))) @ rot("x", -10), m), color, "cloth", node)
    put(at(box((wide - 0.2, 0.62, 0.14), (0, 0.56, -0.36), 0.05, 3), m), color, "cloth", node)
    for s in (-1, 1):
        put(at(box((0.20, 0.50, 0.80), (s * (wide / 2 - 0.10), 0.34, 0.0), 0.04, 2), m), color, "cloth", node)
        put(at(rod((s * (wide / 2 - 0.10), 0.60, -0.40), (s * (wide / 2 - 0.10), 0.60, 0.42), 0.115, 14), m), color, "cloth", node)
        for z in (-0.32, 0.32):
            put(at(rod((s * (wide / 2 - 0.12), 0.0, z), (s * (wide / 2 - 0.12), 0.13, z), 0.02, 8, 0.03), m), WALNUT, "wood", node)
    for x, c in pillows:
        put(at(box((0.38, 0.38, 0.12), (0, 0, 0), 0.055, 3), Matrix.Translation(V((x, 0.70, -0.08))) @ rot("x", -18) @ rot("z", 12), m), srgb(c), "cloth", node)
    a, b = m @ V((-wide / 2, 0, -0.42)), m @ V((wide / 2, 0.8, 0.42))
    kit.solid((min(a.x, b.x), p[1], min(a.z, b.z)), (max(a.x, b.x), p[1] + 0.80, max(a.z, b.z)))


def rug(x, y, z, w, d, colors, node="Things"):
    for k, c in enumerate(colors):
        s = 1 - 0.11 * k
        put(box((w - (1 - s) * d * 1.6, 0.010 + 0.0015 * k, d * s), (x, y + 0.005, z)), srgb(c), "cloth", node)


def lampshade(p, stand, node="Things", color=0xFFE2A8, r=0.19, lit=True):
    x, y, z = p
    put(rod((x, y, z), (x, y + 0.02, z), 0.12 if stand > 0.6 else 0.07, 18), BRASS, "gunmetal.chrome", node)
    put(rod((x, y, z), (x, y + stand, z), 0.012, 8), BRASS, "gunmetal.chrome", node)
    put(lathe([(0, r), (0.24, r * 0.62)], (x, y + stand - 0.05, z), (x, y + stand + 1, z), 20, True), srgb(color), "resin.glow" if lit else "cloth", node, ao=0)


def picture(p, turn, w, h, seed, node="Things"):
    m = Matrix.Translation(V(p)) @ rot("y", turn)
    f = 0.05
    parts = [box((w + 2 * f, f, 0.03), (0, s * (h / 2 + f / 2), 0.015)) for s in (-1, 1)] + [box((f, h, 0.03), (s * (w / 2 + f / 2), 0, 0.015)) for s in (-1, 1)]
    put(at(join(*parts), m), srgb(0x7A5A20), "gunmetal", node)
    canvas = dice(box((w, h, 0.01), (0, 0, 0.008)), 0.05, "xy")
    back = m.inverted()

    def scene(q, n):
        q = back @ q
        u, v = q.x / w, q.y / h
        hill = -0.10 + 0.13 * math.sin(u * 7 + seed) + 0.05 * math.sin(u * 17 + seed * 3)
        if v > hill:
            return mix(srgb(0xE8C890), srgb(0x5E86A8), (v - hill) * 1.8)
        return mix(srgb(0x4E6A34), srgb(0x2A3A20), 0.5 + 0.8 * noise(V((u * 5, v * 5, seed)), 1.0))

    put(at(canvas, m), node=node, paint=scene, ao=0.4)


def books(x0, x1, y, z, turn_mid, turn, node="Things", deep=0.17):
    m = Matrix.Translation(V(turn_mid)) @ rot("y", turn)
    u = x0
    while u < x1 - 0.05:
        w, h = float(rng.uniform(0.022, 0.055)), float(rng.uniform(0.19, 0.27))
        c = [0x6E2420, 0x2C4A3A, 0x1F3352, 0xB89A5A, 0x4A3424, 0x8A8578, 0x5A2A48][int(rng.integers(7))]
        put(at(box((w - 0.003, h, deep), (u + w / 2, y + h / 2, z)), m), srgb(c), "cloth", node)
        u += w


def shelf(p, turn, w, h, node="Things", rows=5, solid=True, full=True):
    m = Matrix.Translation(V(p)) @ rot("y", turn)
    parts = [box((0.03, h, 0.28), (s * (w / 2 - 0.015), h / 2, 0)) for s in (-1, 1)] + [box((w, 0.028, 0.28), (0, 0.06 + k * (h - 0.08) / rows, 0)) for k in range(rows + 1)] + [box((w, h, 0.012), (0, h / 2, -0.135))]
    put(at(join(*parts), m), WALNUT, "wood", node)
    if full:
        for k in range(rows):
            books(-w / 2 + 0.04, w / 2 - 0.05 - float(rng.uniform(0, 0.25)), 0.076 + k * (h - 0.08) / rows, -0.01, p, turn, node)
    a, b = m @ V((-w / 2, 0, -0.14)), m @ V((w / 2, 0, 0.14))
    if solid:
        kit.solid((min(a.x, b.x), p[1], min(a.z, b.z)), (max(a.x, b.x), p[1] + h, max(a.z, b.z)))


def curtains(axis, face, mid, y, w, h, color, node, side):
    """Two folded cloths and their rod, on the inside of a window."""
    P_ = (lambda u, v, d: (mid + u, v, face - side * d)) if axis == "x" else (lambda u, v, d: (face - side * d, v, mid + u))
    put(rod(P_(-w / 2 - 0.22, y + h + 0.16, 0.09), P_(w / 2 + 0.22, y + h + 0.16, 0.09), 0.012, 8), BRASS, "gunmetal.chrome", node)
    for s in (-1, 1):
        bm, rows = bmesh.new(), []
        for j in range(9):
            t = j / 8
            row = []
            for i in range(17):
                u = i / 16
                wide = 0.30 * (1 - 0.22 * math.sin(math.pi * t * 0.9))
                x = s * (w / 2 + 0.17 - u * wide)
                row.append(bm.verts.new(P_(x, y + h + 0.15 - t * (h + 0.32), 0.09 + 0.028 * math.sin(u * 22 + t))))
            rows.append(row)
        for a, b in zip(rows, rows[1:]):
            for i in range(16):
                bm.faces.new((a[i], a[i + 1], b[i + 1], b[i]))
        back = bm.copy()
        bmesh.ops.reverse_faces(back, faces=back.faces)
        for v in back.verts:
            v.co += V(P_(0, 0, 0.004)) - V(P_(0, 0, 0))
        put(bm, color, "cloth", node, smooth=80)
        put(back, color, "cloth", node, smooth=80)


CLOTH = {"living": 0xC8B48A, "dining": 0x6E1F22, "main": 0xE9E4D4, "second": 0xB8606A, "kid": 0x4A7AA8, "nursery": 0xF0E8D0, "hall": 0xE9E4D4, "landing": 0xE9E4D4}
for axis, c, a, b, lo, hi, t, holes in walls[:4]:
    s = 1 if c > 0 else -1
    for h in holes:
        if h[2] < G + 0.1 or h[1] - h[0] < 0.9:
            continue
        mid = (h[0] + h[1]) / 2
        r = room(V((mid, h[2], c - s * 0.5)) if axis == "x" else V((c - s * 0.5, h[2], mid)))
        if r in CLOTH:
            curtains(axis, c - s * t / 2, mid, h[2], h[1] - h[0], h[3] - h[2], srgb(CLOTH[r]), "Things" if h[2] < CEIL else "Upstairs", s)

# Living room
rug(-2.55, G, 2.3, 3.0, 2.1, (0x5A1C1C, 0xC8A870, 0x1F3044, 0x8A2A26))
sofa((-2.4, G, 0.62), 0, 2.15, srgb(0x4C6A52), pillows=((-0.62, 0xC8A050), (0.60, 0x8A2A26)))
sofa((-0.75, G, 3.55), 215, 0.98, srgb(0x8A4A2C))
table((-2.55, G, 2.15), 1.15, 0.60, 0.44)
for k, c in enumerate((0x2C4A6A, 0x8A2A26, 0xD8D0B8)):
    put(at(box((0.26 - k * 0.02, 0.03, 0.20), (0, G + 0.455 + k * 0.03, 0)), rot("y", 10 * k), (-2.80, 0, 2.12)), srgb(c), "cloth", "Things")
put(lathe([(0, 0.05), (0.03, 0.07), (0.10, 0.085), (0.16, 0.045), (0.21, 0.055)], (-2.25, G + 0.44, 2.15), (-2.25, 5, 2.15), 18), srgb(0x3A6A8A), "plain.gloss", "Things")
for k in range(9):
    a = k * 0.7
    tip = V((-2.25 + 0.10 * math.cos(a), G + 0.80 + 0.05 * math.sin(k * 2.3), 2.15 + 0.10 * math.sin(a)))
    put(tube([(-2.25, G + 0.62, 2.15), tip], 0.004, 4), srgb(0x3A6A2A), node="Things")
    put(at(lathe([(0, 0.0), (0.012, 0.03), (0.03, 0.034), (0.045, 0.0)], (0, 0, 0), (0, 1, 0), 8), tip), srgb([0xE8D040, 0xF0F0E8, 0xD85A70][k % 3]), node="Things")
lampshade((-3.75, G, 0.55), 1.52)
kit.lamp((1.0, 0.80, 0.55), (-3.2, G + 1.75, 0.9), 6.0)
shelf((-0.45, G, 0.22), 0, 1.35, 2.05)
picture((-XI + 0.375, G + 1.95, FZ), 90, 0.80, 0.52, 2.0)
picture((0.90 - 0.075, G + 1.65, 0.70), -90, 0.42, 0.52, 5.0)
# A radio of the time and a clock over the fireplace
put(bevel(box((0.62, 0.92, 0.36), (-2.5, G + 0.46, ZI - 0.22)), 0.03, 3), WALNUT, "wood", "Things")
put(box((0.40, 0.34, 0.01), (-2.5, G + 0.34, ZI - 0.405)), srgb(0xB89868), "cloth", "Things")
put(box((0.30, 0.10, 0.01), (-2.5, G + 0.72, ZI - 0.405)), srgb(0xFFD890), "resin.glow", "Things", ao=0)
for x in (-2.62, -2.5, -2.38):
    put(rod((x, G + 0.60, ZI - 0.40), (x, G + 0.60, ZI - 0.43), 0.02, 12), BRASS, "gunmetal.chrome", "Things")
kit.solid((-2.82, G, ZI - 0.40), (-2.18, G + 0.92, ZI))
put(bevel(box((0.14, 0.26, 0.24), (FX + 0.28, G + 1.455, FZ)), 0.03, 3), WALNUT, "wood", "Things")
put(rod((FX + 0.352, G + 1.47, FZ), (FX + 0.358, G + 1.47, FZ), 0.085, 24), srgb(0xF2EDD8), node="Things")
for s in (-1, 1):
    put(rod((FX + 0.28, G + 1.325, FZ + s * 0.70), (FX + 0.28, G + 1.55, FZ + s * 0.70), 0.014, 10), srgb(0xF0EAD8), node="Things")
    put(rod((FX + 0.28, G + 1.32, FZ + s * 0.70), (FX + 0.28, G + 1.35, FZ + s * 0.70), 0.05, 14, 0.02), BRASS, "gunmetal.chrome", "Things")

# Hall
rug(2.1, G, 2.6, 1.1, 2.4, (0x5A1C1C, 0xC8A870, 0x5A1C1C))
table((1.22, G, 0.42), 0.36, 0.72, 0.80)
put(rod((1.22, G + 0.80, 0.42), (1.22, G + 0.83, 0.42), 0.07, 14), srgb(0x101012), "plain.gloss", "Things")  # telephone
put(rod((1.22, G + 0.83, 0.42), (1.22, G + 1.05, 0.42), 0.012, 8), srgb(0x101012), "plain.gloss", "Things")
put(rod((1.22, G + 1.05, 0.42), (1.30, G + 1.07, 0.42), 0.02, 12, 0.045), srgb(0x101012), "plain.gloss", "Things")
newel((1.25, G, 1.02), 1.65)
for k in range(4):
    a = math.radians(45 + 90 * k)
    put(tube([(1.25, G + 1.58, 1.02), (1.25 + 0.12 * math.cos(a), G + 1.60, 1.02 + 0.12 * math.sin(a)), (1.25 + 0.16 * math.cos(a), G + 1.70, 1.02 + 0.16 * math.sin(a))], 0.010, 6), BRASS, "gunmetal.chrome", "Things")
put(lathe([(0, 0.17), (0.02, 0.17), (0.03, 0.10), (0.12, 0.095), (0.15, 0.06), (0.155, 0)], (1.30, G + 1.72, 0.96), (1.30, 5, 0.96), 18), srgb(0x3A3024), "cloth", "Things")
kit.solid((1.15, G, 0.92), (1.35, G + 1.7, 1.12))
for x, z, y in ((2.1, 1.6, CEIL), (-2.4, -2.2, CEIL), (2.3, -2.6, CEIL), (2.2, 0.6, TOP), (-2.2, 2.4, TOP), (-2.2, -2.1, TOP), (1.9, -3.0, TOP), (3.9, -3.0, TOP), (2.9, 3.6, TOP)):
    node = "Things" if y == CEIL else "Upstairs"
    if (x, z) == (-2.4, -2.2):
        continue
    put(rod((x, y - 0.03, z), (x, y, z), 0.12, 20), BRASS, "gunmetal.chrome", node)
    put(lathe([(0, 0.05), (0.02, 0.13), (0.09, 0.15), (0.15, 0.10), (0.17, 0.0)], (x, y - 0.03, z), (x, y - 1, z), 20), srgb(0xFFF0D0), "resin.glow", node, ao=0)
    kit.lamp((1.0, 0.86, 0.66), (x, y - 0.45, z), 5.0)

# Dining room
rug(-2.4, G, -2.2, 3.3, 2.5, (0x1F3044, 0xC8A870, 0x1F3044))
table((-2.4, G, -2.2), 1.95, 1.0, 0.76)
for x in (-3.0, -1.8):
    chair((x, G, -2.2 - 0.62), 0)
    chair((x, G, -2.2 + 0.62), 180)
chair((-2.4 - 1.22, G, -2.2), 90)
chair((-2.4 + 1.22, G, -2.2), -90)
put(box((0.50, 0.006, 1.02), (-2.4, G + 0.763, -2.2)), srgb(0xF0ECE0), "cloth", "Things")
for x, z in ((-3.0, -2.55), (-1.8, -2.55), (-3.0, -1.85), (-1.8, -1.85), (-3.22, -2.2), (-1.58, -2.2)):
    put(lathe([(0, 0.06), (0.004, 0.09), (0.014, 0.125), (0.016, 0.115), (0.006, 0.0)], (x, G + 0.762, z), (x, 5, z), 22), srgb(0xF4F2EA), "plain.gloss", "Things")
put(lathe([(0, 0.07), (0.02, 0.05), (0.05, 0.06), (0.12, 0.17), (0.13, 0.165), (0.07, 0.06), (0.06, 0)], (-2.4, G + 0.766, -2.2), (-2.4, 5, -2.2), 24), srgb(0xE8E4D8), "plain.gloss", "Things")
for k in range(8):
    a = k * 0.8
    r = 0.085 if k < 7 else 0
    put(at(lathe([(0, 0.0), (0.008, 0.025), (0.035, 0.038), (0.062, 0.025), (0.07, 0.0)], (0, 0, 0), (0, 1, 0), 10), (-2.4 + r * math.cos(a), G + 0.86 + 0.02 * (k == 7), -2.2 + r * math.sin(a))), srgb([0xB02018, 0xD89020, 0x7A9A30][k % 3]), "plain.gloss", "Things")
put(rod((-2.4, CEIL - 0.75, -2.2), (-2.4, CEIL, -2.2), 0.010, 8), BRASS, "gunmetal.chrome", "Things")  # chandelier
for k in range(6):
    a = math.tau * k / 6
    c, s_ = math.cos(a), math.sin(a)
    put(tube([(-2.4, CEIL - 0.72, -2.2), (-2.4 + 0.16 * c, CEIL - 0.80, -2.2 + 0.16 * s_), (-2.4 + 0.32 * c, CEIL - 0.74, -2.2 + 0.32 * s_), (-2.4 + 0.34 * c, CEIL - 0.66, -2.2 + 0.34 * s_)], 0.011, 6), BRASS, "gunmetal.chrome", "Things")
    put(lathe([(0, 0.022), (0.05, 0.03), (0.10, 0.0)], (-2.4 + 0.34 * c, CEIL - 0.66, -2.2 + 0.34 * s_), (-2.4 + 0.34 * c, 9, -2.2 + 0.34 * s_), 10), srgb(0xFFE6B0), "resin.glow", "Things", ao=0)
kit.lamp((1.0, 0.82, 0.58), (-2.4, CEIL - 0.9, -2.2), 5.5)
put(bevel(box((1.5, 0.92, 0.48), (-0.95, G + 0.46, -ZI + 0.26)), 0.01, 2), WALNUT, "wood", "Things")  # sideboard
for k in range(3):
    put(bevel(box((0.44, 0.56, 0.014), (-1.43 + k * 0.48, G + 0.34, -ZI + 0.505)), 0.005, 1), srgb(0x5E3A24), "wood", "Things")
    put(bevel(box((0.44, 0.17, 0.014), (-1.43 + k * 0.48, G + 0.76, -ZI + 0.505)), 0.005, 1), srgb(0x5E3A24), "wood", "Things")
    put(rod((-1.43 + k * 0.48, G + 0.76, -ZI + 0.51), (-1.43 + k * 0.48, G + 0.76, -ZI + 0.535), 0.014, 10), BRASS, "gunmetal.chrome", "Things")
kit.solid((-1.72, G, -ZI), (-0.18, G + 0.92, -ZI + 0.50))
picture((-0.95, G + 1.65, -ZI + 0.005), 0, 0.95, 0.60, 8.0)

# Kitchen: counters along the back and the right wall
SAGE, TOPW = srgb(0x8FA88C), srgb(0xA8713C)


def counter(x0, x1, z0, z1, face, doors):
    """Low cabinet; `face` is where it looks: (dx, dz)."""
    x, z = (x0 + x1) / 2, (z0 + z1) / 2
    put(box((x1 - x0 - 0.05 * abs(face[0]), 0.78, z1 - z0 - 0.05 * abs(face[1])), (x, G + 0.49, z)), SAGE, node="Things")
    put(box((x1 - x0 - 0.12 * abs(face[0]), 0.10, z1 - z0 - 0.12 * abs(face[1])), (x, G + 0.05, z)), srgb(0x20241F), node="Things")
    put(bevel(box((x1 - x0 + 0.02, 0.04, z1 - z0 + 0.02), (x, G + 0.90, z)), 0.006, 1), TOPW, "wood", "Things")
    for k in range(doors):
        t = (k + 0.5) / doors
        if face[1]:
            w, c = (x1 - x0) / doors - 0.03, (x0 + (x1 - x0) * t, 0, z + face[1] * ((z1 - z0) / 2 - 0.02))
            for y, h in ((0.36, 0.46), (0.75, 0.20)):
                put(bevel(box((w, h, 0.02), (c[0], G + y + 0.03, c[2])), 0.005, 1), mix(SAGE, (1, 1, 1), 0.12), node="Things")
            put(rod((c[0], G + 0.78, c[2]), (c[0], G + 0.78, c[2] + face[1] * 0.035), 0.013, 10), BRASS, "gunmetal.chrome", "Things")
            put(rod((c[0] + w * 0.38, G + 0.55, c[2]), (c[0] + w * 0.38, G + 0.55, c[2] + face[1] * 0.035), 0.013, 10), BRASS, "gunmetal.chrome", "Things")
        else:
            w, c = (z1 - z0) / doors - 0.03, (x + face[0] * ((x1 - x0) / 2 - 0.02), 0, z0 + (z1 - z0) * t)
            for y, h in ((0.36, 0.46), (0.75, 0.20)):
                put(bevel(box((0.02, h, w), (c[0], G + y + 0.03, c[2])), 0.005, 1), mix(SAGE, (1, 1, 1), 0.12), node="Things")
            put(rod((c[0], G + 0.78, c[2]), (c[0] + face[0] * 0.035, G + 0.78, c[2]), 0.013, 10), BRASS, "gunmetal.chrome", "Things")
    kit.solid((x0, G, z0), (x1, G + 0.92, z1))


zk = -ZI
counter(0.08, 3.35, zk, zk + 0.62, (0, 1), 6)
counter(XI - 0.62, XI, -3.05, -2.10, (-1, 0), 2)
sx = 1.9  # sink, under the window
put(box((0.80, 0.10, 0.46), (sx, G + 0.945, zk + 0.31), 0.03, 3), srgb(0xF2F4F0), "plain.gloss", "Things")
put(box((0.68, 0.012, 0.34), (sx, G + 0.992, zk + 0.31), 0.0), srgb(0x9AA4A4), "gunmetal", "Things")
put(tube([(sx, G + 0.96, zk + 0.10), (sx, G + 1.22, zk + 0.10), (sx, G + 1.27, zk + 0.17), (sx, G + 1.24, zk + 0.26), (sx, G + 1.18, zk + 0.27)], 0.013, 8), CHROME, "gunmetal.chrome", "Things")
for d in (-0.11, 0.11):
    put(rod((sx + d, G + 0.98, zk + 0.10), (sx + d, G + 1.05, zk + 0.10), 0.022, 10), CHROME, "gunmetal.chrome", "Things")
for x0_, x1_ in ((0.10, 1.10), (2.70, 3.35)):  # wall cabinets
    put(box((x1_ - x0_, 0.78, 0.34), ((x0_ + x1_) / 2, G + 1.90, zk + 0.17)), SAGE, node="Things")
    n = round((x1_ - x0_) / 0.48)
    for k in range(n):
        w = (x1_ - x0_) / n
        put(bevel(box((w - 0.03, 0.72, 0.02), (x0_ + (k + 0.5) * w, G + 1.90, zk + 0.345)), 0.005, 1), mix(SAGE, (1, 1, 1), 0.12), node="Things")
        put(rod((x0_ + (k + 0.85) * w, G + 1.62, zk + 0.35), (x0_ + (k + 0.85) * w, G + 1.62, zk + 0.38), 0.012, 10), BRASS, "gunmetal.chrome", "Things")
ENAMEL = srgb(0xEEEFE8)
ox, oz = XI - 0.34, -1.68  # stove
put(bevel(box((0.66, 0.90, 0.76), (ox, G + 0.47, oz)), 0.02, 3), ENAMEL, "plain.gloss", "Things")
put(bevel(box((0.10, 0.40, 0.76), (XI - 0.06, G + 1.10, oz)), 0.02, 3), ENAMEL, "plain.gloss", "Things")
put(box((0.02, 0.34, 0.56), (ox - 0.335, G + 0.44, oz), 0.01), srgb(0x16181A), "resin.glass", "Things")
put(tube([(ox - 0.35, G + 0.68, oz - 0.26), (ox - 0.385, G + 0.68, oz - 0.24), (ox - 0.385, G + 0.68, oz + 0.24), (ox - 0.35, G + 0.68, oz + 0.26)], 0.010, 6), CHROME, "gunmetal.chrome", "Things")
for i in (-0.16, 0.14):
    for j in (-0.19, 0.19):
        for r in (0.045, 0.085):
            put(tube([(ox + i + r * math.cos(t), G + 0.935, oz + j + r * math.sin(t)) for t in np.linspace(0, math.tau, 17)], 0.009, 5), srgb(0x121214), "gunmetal", "Things")
for k in range(5):
    put(rod((ox - 0.33, G + 0.83, oz - 0.28 + k * 0.14), (ox - 0.36, G + 0.83, oz - 0.28 + k * 0.14), 0.022, 12), srgb(0xC02018), "plain.gloss", "Things")
put(lathe([(0, 0.09), (0.01, 0.10), (0.12, 0.10), (0.16, 0.07), (0.17, 0.02), (0.20, 0.02)], (ox + 0.14, G + 0.94, oz - 0.19), (ox + 0.14, 5, oz - 0.19), 20), srgb(0xB02820), "plain.gloss", "Things")
kit.solid((XI - 0.68, G, oz - 0.38), (XI, G + 0.95, oz + 0.38))
fx = 0.46  # refrigerator, against the wall of the hall
put(bevel(box((0.74, 1.72, 0.68), (fx, G + 0.88, -0.66 - 0.36)), 0.09, 5), srgb(0xBFD8D0), "plain.gloss", "Things")
put(box((0.75, 0.008, 0.69), (fx, G + 1.28, -1.02)), srgb(0x6A7A74), node="Things")
put(box((0.03, 0.26, 0.05), (fx + 0.28, G + 1.08, -1.385), 0.012), CHROME, "gunmetal.chrome", "Things")
put(box((0.03, 0.14, 0.05), (fx + 0.28, G + 1.42, -1.385), 0.012), CHROME, "gunmetal.chrome", "Things")
kit.solid((fx - 0.37, G, -1.38), (fx + 0.37, G + 1.74, -0.66))
table((2.35, G, -2.45), 1.10, 0.75, 0.75, color=srgb(0xB8864E))
for x, z, a in ((2.35 - 0.80, -2.45, 90), (2.35 + 0.80, -2.45, -90)):
    chair((x, G, z), a, color=srgb(0xB8864E), seat_=srgb(0xB02820))
for i in range(4):  # jars and a loaf
    put(lathe([(0, 0.05), (0.11 + 0.02 * i, 0.055), (0.125 + 0.02 * i, 0.04), (0.14 + 0.02 * i, 0.045), (0.155 + 0.02 * i, 0.0)], (0.35 + i * 0.16, G + 0.92, zk + 0.22), (0.35 + i * 0.16, 5, zk + 0.22), 16), srgb([0xC8483A, 0xE8D8A8, 0x4A7A8A, 0xD8A850][i]), "plain.gloss", "Things")
put(box((0.30, 0.11, 0.13), (2.35, G + 0.81, -2.45), 0.05, 4), srgb(0xB87838), "cloth", "Things")
put(rod((3.05, G + 2.05, -0.665), (3.05, G + 2.05, -0.70), 0.15, 28), srgb(0xF4F2EA), node="Things")
put(tube([(3.05 + 0.15 * math.cos(t), G + 2.05 + 0.15 * math.sin(t), -0.69) for t in np.linspace(0, math.tau, 29)], 0.014, 6), srgb(0xB02820), "plain.gloss", "Things")
for w, l, a in ((0.012, 0.08, 50), (0.008, 0.12, 170)):
    put(at(box((w, l, 0.004), (0, l / 2, 0)), rot("z", a), (3.05, G + 2.05, -0.704)), srgb(0x101010), node="Things")


# Bedrooms
def bed(p, turn, w, color, node="Upstairs", wood=WALNUT):
    """Its head is at -Z before turning."""
    m = Matrix.Translation(V(p)) @ rot("y", turn)
    put(at(join(bevel(box((w + 0.08, 1.12, 0.05), (0, 0.60, -1.03)), 0.02, 2), bevel(box((w + 0.08, 0.62, 0.05), (0, 0.35, 1.03)), 0.02, 2), box((w, 0.16, 2.02), (0, 0.27, 0))), m), wood, "wood", node)
    put(at(box((w - 0.02, 0.22, 1.98), (0, 0.44, 0), 0.05, 3), m), srgb(0xF0EEE6), "cloth", node)
    quilt = dice(box((w + 0.10, 0.12, 1.45), (0, 0.535, 0.28), 0.05, 3), 0.17, "xz")
    back = m.inverted()

    def patch(q, n):
        q = back @ q
        k = (int(math.floor(q.x / 0.17)) + int(math.floor(q.z / 0.17))) % 2
        return mix(color, (0.8, 0.78, 0.7), 0.55 * k)

    put(at(quilt, m), mat="cloth", node=node, paint=patch)
    n = 2 if w > 1.2 else 1
    for k in range(n):
        x = (k - (n - 1) / 2) * w * 0.48
        put(at(box((min(0.62, w * 0.62 if n == 1 else w * 0.44), 0.15, 0.38), (0, 0, 0), 0.07, 4), Matrix.Translation(V((x, 0.63, -0.74))) @ rot("x", -14), m), srgb(0xF6F4EE), "cloth", node)
    a, b = m @ V((-w / 2 - 0.04, 0, -1.05)), m @ V((w / 2 + 0.04, 0, 1.05))
    kit.solid((min(a.x, b.x), p[1], min(a.z, b.z)), (max(a.x, b.x), p[1] + 0.62, max(a.z, b.z)))


def chest(p, turn, w, h, d, rows, cols=1, node="Upstairs", wood=WALNUT, knobs=True):
    m = Matrix.Translation(V(p)) @ rot("y", turn)
    put(at(bevel(box((w, h - 0.08, d), (0, h / 2 + 0.04, 0)), 0.01, 1), m), wood, "wood", node)
    put(at(bevel(box((w + 0.05, 0.035, d + 0.04), (0, h, 0)), 0.008, 1), m), wood, "wood", node)
    for i in range(rows):
        for j in range(cols):
            hh, ww = (h - 0.16) / rows, (w - 0.04) / cols
            c = (-(w - 0.04) / 2 + (j + 0.5) * ww, 0.12 + (i + 0.5) * hh, d / 2 + 0.006)
            put(at(bevel(box((ww - 0.02, hh - 0.02, 0.016), c), 0.005, 1), m), mix(wood, (1, 1, 1), 0.06), "wood", node)
            for s in ((-0.25, 0.25) if ww > 0.5 else (0.0,)):
                put(at(rod((c[0] + s * ww, c[1], c[2]), (c[0] + s * ww, c[1], c[2] + 0.03), 0.013, 8), m), BRASS, "gunmetal.chrome", node)
    a, b = m @ V((-w / 2, 0, -d / 2)), m @ V((w / 2, 0, d / 2))
    kit.solid((min(a.x, b.x), p[1], min(a.z, b.z)), (max(a.x, b.x), p[1] + h, max(a.z, b.z)))


def mirror(p, turn, w, h, node="Upstairs", frame=WALNUT):
    m = Matrix.Translation(V(p)) @ rot("y", turn)
    put(at(bevel(box((w + 0.08, h + 0.08, 0.03), (0, 0, 0)), 0.01, 1), m), frame, "wood", node)
    put(at(box((w, h, 0.004), (0, 0, 0.018)), m), srgb(0xC8D4D8), "gunmetal.chrome", node, ao=0.3)


rug(-2.1, U, 2.35, 2.6, 2.2, (0x4A5A78, 0xD8CCB0, 0x4A5A78), "Upstairs")
bed((-3.72, U, 2.40), 90, 1.55, srgb(0x2F4F7A))
for z in (1.28, 3.52):
    chest((-4.52, U, z), 90, 0.44, 0.58, 0.40, 2)
    lampshade((-4.55, U + 0.60, z), 0.34, "Upstairs", r=0.14)
kit.lamp((1.0, 0.78, 0.52), (-4.2, U + 1.1, 1.4), 3.0)
chest((-2.0, U, 0.62), 0, 1.20, 0.92, 0.46, 3, 2)
mirror((-2.0, U + 1.50, 0.385), 0, 0.80, 0.90)
chest((0.55, U, 3.55), -90, 1.10, 2.0, 0.55, 1, 2)
picture((0.90 - 0.075, U + 1.6, 0.75), -90, 0.40, 0.50, 3.3, "Upstairs")
rug(-2.3, U, -2.0, 2.2, 1.7, (0x8A4A50, 0xE8DCC0, 0x8A4A50), "Upstairs")
bed((-2.2, U, -3.20), 0, 1.35, srgb(0x9A3A48))
chest((-3.25, U, -4.05), 0, 0.44, 0.58, 0.40, 2)
lampshade((-3.25, U + 0.60, -4.05), 0.34, "Upstairs", r=0.14)
chest((-4.52, U, -0.45), 90, 1.05, 1.95, 0.52, 1, 2)
shelf((-1.2, U, 0.08), 180, 1.10, 1.70, "Upstairs", 4)
table((0.35, U, -3.55), 0.60, 1.10, 0.76, "Upstairs")
chair((-0.18, U, -3.55), 90, "Upstairs", seat_=srgb(0xD8A8A0))
mirror((0.90 - 0.08, U + 1.35, -3.55), -90, 0.60, 0.70)
# Small bedroom
bed((4.25, U, -3.15), 0, 0.95, srgb(0x3A78A8), wood=PINE)
chest((3.25, U, -4.02), 0, 0.55, 0.72, 0.42, 3, wood=PINE)
for k, c in enumerate((0xC83028, 0x2F68A8, 0xE8B820, 0x3A8A4A)):  # blocks and a ball
    put(at(box((0.075, 0.075, 0.075), (0, 0, 0), 0.006), rot("y", 23 * k), (3.32 + 0.05 * k, U + 0.04 + 0.075 * (k == 3), -2.35 + 0.10 * (k % 2))), srgb(c), node="Upstairs")
ball = bmesh.new()
bmesh.ops.create_uvsphere(ball, u_segments=16, v_segments=10, radius=0.11)
put(at(ball, (3.35, U + 0.11, -1.95)), node="Upstairs", mat="plain.gloss", smooth=80, paint=lambda p, n: srgb(0xD83028) if int(math.floor((math.atan2(p.z + 1.95, p.x - 3.35) + math.pi) / math.tau * 6)) % 2 else srgb(0xF4F0E4))
# Nursery: cradle, rocking chair, wardrobe
cx, cz = 4.25, 3.72
for s in (-1, 1):
    rail([(cx - 0.48, U + 0.22, cz + s * 0.29), (cx + 0.48, U + 0.22, cz + s * 0.29)], 0.66, "Upstairs", 0.075, TRIM)
    put(bevel(box((0.04, 0.86, 0.62), (cx + s * 0.50, U + 0.47, cz)), 0.02, 2), TRIM, node="Upstairs")
put(box((0.96, 0.14, 0.56), (cx, U + 0.33, cz), 0.04, 3), srgb(0xF2E8C8), "cloth", "Upstairs")
put(box((0.60, 0.07, 0.56), (cx + 0.12, U + 0.42, cz), 0.03, 3), srgb(0xA8C8D8), "cloth", "Upstairs")
kit.solid((cx - 0.52, U, cz - 0.32), (cx + 0.52, U + 0.9, cz + 0.32))
chair((1.65, U, 3.75), 135, "Upstairs", seat_=srgb(0xA8C8D8))
chest((1.30, U, 3.20), 0, 0.50, 0.78, 0.40, 3, wood=TRIM)
rug(2.8, U, 3.65, 1.4, 1.0, (0xD8A8A0, 0xF4ECD8), "Upstairs")
# Bathroom: tub with feet, sink, toilet
WH = srgb(0xF6F8F6)
tx, tz = 2.38, -3.45
tub = bmesh.new()
rings = []
for w, l, y in ((0.20, 0.52, 0.16), (0.29, 0.68, 0.22), (0.35, 0.78, 0.42), (0.375, 0.82, 0.60), (0.41, 0.86, 0.615), (0.40, 0.85, 0.63), (0.35, 0.80, 0.60), (0.32, 0.74, 0.40), (0.26, 0.64, 0.25), (0.16, 0.45, 0.21)):
    ring = []
    for k in range(32):
        t = math.tau * k / 32
        c, s_ = math.cos(t), math.sin(t)
        ring.append(tub.verts.new((tx + w * math.copysign(abs(c) ** 0.75, c), U + y, tz + l * math.copysign(abs(s_) ** 0.75, s_))))
    rings.append(ring)
for a, b in zip(rings, rings[1:]):
    for k in range(32):
        tub.faces.new((a[k], a[(k + 1) % 32], b[(k + 1) % 32], b[k]))
tub.faces.new(rings[0])
tub.faces.new(rings[-1])
outward(tub)
put(tub, WH, "plain.gloss", "Upstairs", smooth=60)
for i in (-1, 1):
    for j in (-1, 1):
        put(tube([(tx + i * 0.24, U + 0.24, tz + j * 0.55), (tx + i * 0.32, U + 0.14, tz + j * 0.60), (tx + i * 0.31, U + 0.02, tz + j * 0.60)], 0.03, 8), BRASS, "gunmetal.chrome", "Upstairs")
put(tube([(tx, U + 0.55, tz - 0.90), (tx, U + 0.78, tz - 0.90), (tx, U + 0.80, tz - 0.74), (tx, U + 0.74, tz - 0.72)], 0.018, 8), CHROME, "gunmetal.chrome", "Upstairs")
kit.solid((tx - 0.42, U, tz - 0.88), (tx + 0.42, U + 0.63, tz + 0.88))
bx, bz = 1.22, -2.35  # sink on a foot
put(lathe([(0, 0.13), (0.03, 0.12), (0.10, 0.07), (0.55, 0.06), (0.68, 0.10), (0.72, 0.20)], (bx, U, bz), (bx, 9, bz), 20), WH, "plain.gloss", "Upstairs", smooth=60)
put(box((0.46, 0.13, 0.58), (bx, U + 0.79, bz), 0.05, 4), WH, "plain.gloss", "Upstairs")
put(rod((bx + 0.03, U + 0.848, bz), (bx + 0.03, U + 0.858, bz), 0.16, 24), srgb(0xBFC8C8), "plain.gloss", "Upstairs")
put(tube([(bx - 0.17, U + 0.85, bz), (bx - 0.17, U + 0.98, bz), (bx - 0.06, U + 0.98, bz), (bx - 0.05, U + 0.93, bz)], 0.014, 8), CHROME, "gunmetal.chrome", "Upstairs")
mirror((0.96 + 0.03, U + 1.55, bz), 90, 0.52, 0.68, frame=TRIM)
kit.solid((0.96, U, bz - 0.3), (1.46, U + 0.86, bz + 0.3))
wx, wz = 1.28, -3.55  # toilet
put(lathe([(0, 0.12), (0.10, 0.10), (0.22, 0.12), (0.36, 0.19), (0.40, 0.20)], (wx, U, wz), (wx, 9, wz), 24), WH, "plain.gloss", "Upstairs", smooth=60)
put(rod((wx, U + 0.40, wz), (wx, U + 0.43, wz), 0.215, 28), WALNUT, "wood", "Upstairs")
put(box((0.20, 0.36, 0.44), (1.07, U + 0.62, wz), 0.03, 3), WH, "plain.gloss", "Upstairs")
put(box((0.03, 0.02, 0.09), (1.19, U + 0.73, wz + 0.13), 0.005), CHROME, "gunmetal.chrome", "Upstairs")
kit.solid((0.96, U, wz - 0.23), (1.50, U + 0.8, wz + 0.23))
rug(1.75, U, -2.6, 0.55, 0.85, (0x4A8A98, 0xE8F0EC), "Upstairs")
put(rod((2.80, U + 1.25, -2.35), (2.80, U + 1.25, -1.80), 0.010, 8), CHROME, "gunmetal.chrome", "Upstairs")
put(box((0.02, 0.62, 0.40), (2.80, U + 0.96, -2.07), 0.008), srgb(0x4A8A98), "cloth", "Upstairs")

# Porch: bench that hangs from the roof, lamp and the number
bx, bz = -3.1, 5.45
swing = [box((1.40, 0.03, 0.09), (bx, G + 0.46, bz + d)) for d in (-0.20, -0.09, 0.02, 0.13)] + [box((1.40, 0.09, 0.025), (bx, G + 0.58 + k * 0.13, bz - 0.25 - k * 0.025)) for k in range(4)]
swing += [box((0.05, 0.05, 0.52), (bx + s * 0.62, G + 0.43, bz)) for s in (-1, 1)] + [box((0.05, 0.03, 0.50), (bx + s * 0.68, G + 0.70, bz)) for s in (-1, 1)] + [box((0.05, 0.28, 0.05), (bx + s * 0.68, G + 0.57, bz + 0.22)) for s in (-1, 1)] + [box((0.05, 0.62, 0.05), (bx + s * 0.68, G + 0.72, bz - 0.29)) for s in (-1, 1)]
put(join(*swing), TRIM, "wood")
for s in (-1, 1):
    for d in (-0.26, 0.22):
        put(tube([(bx + s * 0.70, G + 0.46, bz + d), (bx + s * 0.70, BEAM + 0.22, bz - 0.02)], 0.008, 5), srgb(0x55585A), "gunmetal")
kit.solid((bx - 0.72, G + 0.3, bz - 0.35), (bx + 0.72, G + 1.05, bz + 0.25))
put(rod((2.05, BEAM + 0.08, 5.7), (2.05, BEAM + 0.23, 5.7), 0.012, 6), BRASS, "gunmetal.chrome")
put(lathe([(0, 0.06), (0.02, 0.09), (0.18, 0.11), (0.20, 0.05)], (2.05, BEAM - 0.12, 5.7), (2.05, 9, 5.7), 8), srgb(0xFFE8B8), "resin.glow", ao=0)
kit.lamp((1.0, 0.84, 0.60), (2.05, BEAM - 0.3, 5.7), 4.5)
bm = letters("1915", 0.13, (0, 0), 1.1)
put(at(bm, (2.05, G + 2.52, Z + 0.075)), srgb(0x101012))
put(box((0.62, 0.012, 0.42), (2.05, G - 0.008, Z + 0.42)), srgb(0x5A4630), "cloth")
for k in range(3):  # steps of the back door
    h = (G - 0.02) * (3 - k) / 4
    put(box((1.2, h, 0.32), (4.05, h / 2, -Z - 0.16 - k * 0.30)), srgb(0x9A978F), "concrete")
kit.floor(3.45, -Z - 1.06, 4.65, -Z, 0.0, G - 0.02)
kit.save(out, 0.60, 0.34, 28)
