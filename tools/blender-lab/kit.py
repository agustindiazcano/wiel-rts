"""Things that open and break: a hollow body, doors on hinges and panes of glass, each one in its own node.

Besides the `.glb`, `Kit.save` writes a `.txt` that says how they are put together, and the game reads
it (`src/game/models/kits.rs`):
    body NAME                               another mesh of the body
    part NAME px py pz ax ay az DEGREES [MESH YAW]    turns around the axis A at P when it opens
    pane NAME PART [MESH x y z YAW]         glass that goes with PART (`-`: the body)
    floor x0 z0 x1 z1 A B AXIS              where to walk: from the height A to B along x or z
    wheel NAME x y z                        where to put a wheel
    solid PART x0 y0 z0 x1 y1 z1            box that stops people and bullets
    lamp r g b x y z RADIUS                 light
    flash NAME r g b x y z                  lens that flashes, in turns with the next one"""

import os

import coach
from coach import *


def prism(points, view, a, b):
    """A flat outline with thickness: "side" (z, y) from x = a to b, "front" (x, y) from z = a to b, "top" (x, z) from y = a to b."""
    at = {"side": lambda p, d: (d, p[1], p[0]), "front": lambda p, d: (p[0], p[1], d), "top": lambda p, d: (p[0], d, p[1])}[view]
    bm = bmesh.new()
    lo, hi = ([bm.verts.new(at(p, d)) for p in points] for d in (a, b))
    bm.faces.new(lo)
    bm.faces.new(hi)
    n = len(points)
    for k in range(n):
        bm.faces.new((lo[k], lo[(k + 1) % n], hi[(k + 1) % n], hi[k]))
    outward(bm)
    return bm


def closed(bm):
    """Fills the holes of a shell so that it can be cut."""
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if len(e.link_faces) == 1], sides=0)
    outward(bm)
    return bm


def grown(points, by):
    """The outline moved out by `by` meters (in, if negative)."""
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    res = []
    for i, p in enumerate(points):
        a, b = V(points[i - 1]), V(points[(i + 1) % len(points)])
        d0, d1 = (V(p) - a).normalized(), (b - V(p)).normalized()
        n = V((d0.y + d1.y, -d0.x - d1.x))
        n = n.normalized() * (1 if area > 0 else -1) if n.length > 1e-6 else V((0, 0))
        k = by / max(0.5, abs(n.dot(V((d0.y, -d0.x)))))
        res.append((p[0] + n.x * k, p[1] + n.y * k))
    return res


TINT = srgb(0xB9D3CF)


class Kit:
    def __init__(self, name, skins=()):
        """`skins`: the trees of the outside, to know what is painted and what is lined."""
        self.name, self.skins, self.lines, self.pivots = name, skins, [], {}
        coach.NODE[0] = name
        coach.pieces.clear()

    def node(self, part):
        return self.name if part == "-" else f"{self.name}_{part}"

    def door(self, part, pivot, degrees, axis=(0, 1, 0)):
        self.lines.append(f"part {part} {' '.join(f'{v:g}' for v in (*pivot, *axis, degrees))}")
        self.pivots[(self.node(part), 0)] = pivot

    def doors(self, part, pivot, degrees):
        """The left one (+X) and the right one."""
        x, y, z = pivot
        self.door(part + "L", (x, y, z), -degrees)
        self.door(part + "R", (-x, y, z), degrees)

    def add(self, bm, color=None, mat="plain", part="-", smooth=35, paint=None, ao=1.0, both=False):
        """With `both`, a part such as "Front" goes to FrontL, and its mirror to FrontR."""
        side = both and part != "-"
        p = Piece(bm, color=color or BLACK, mat=mat, node=self.node(part + "L" if side else part), smooth=smooth, paint=paint, ao=ao)
        coach.pieces.append(p)
        if both:
            q = p.mirror()
            q.node = self.node(part + "R" if side else part)
            coach.pieces.append(q)

    def skin(self, outer, inner):
        """Paint of a hollow body: `outer(p, n)` where it is on the outside, `inner(p, n)` elsewhere."""
        def paint(p, n):
            for tree in self.skins:
                at, normal, _, d = tree.find_nearest(p)
                if at is not None and d < 0.004 and normal.dot(n) > 0.35:
                    return outer(p, n)
            return inner(p, n)

        return paint

    def pane(self, name, bm, part="-", tint=None, both=False):
        """`bm` is the sheet, looking outside; its other side is made here."""
        back = bm.copy()
        for v in back.verts:
            v.co -= v.normal * 0.005
        bmesh.ops.reverse_faces(back, faces=back.faces)
        sheet = join(bm, back)
        for s in ("L", "R") if both else ("",):
            p = part + s if part != "-" else part
            q = Piece(sheet.copy(), color=tint or TINT, mat="resin", node=self.node(name + s), smooth=60, ao=0)
            if s == "R":
                q = q.mirror()
            if p != "-":
                self.pivots[(q.node, 0)] = self.pivots[(self.node(p), 0)]
            coach.pieces.append(q)
            self.lines.append(f"pane {name + s} {p}")

    def wheels(self, name, places):
        for at in places:
            self.lines.append(f"wheel {name} {' '.join(f'{v:g}' for v in at)}")

    def body(self, name):
        self.lines.append(f"body {name}")

    def floor(self, x0, z0, x1, z1, a, b=None, axis="z"):
        self.lines.append(f"floor {x0:g} {z0:g} {x1:g} {z1:g} {a:g} {a if b is None else b:g} {axis}")

    def solid(self, lo, hi, part="-"):
        self.lines.append(f"solid {part} {' '.join(f'{v:.3f}' for v in (*lo, *hi))}")

    def lamp(self, color, at, radius):
        self.lines.append(f"lamp {' '.join(f'{v:g}' for v in (*color, *at, radius))}")

    def flash(self, name, color, at, lenses):
        for bm in lenses:
            coach.pieces.append(Piece(bm, color=color, mat="resin.glow", node=self.node(name), ao=0.3))
        self.lines.append(f"flash {name} {' '.join(f'{v:g}' for v in (*color, *at))}")

    def leaf(self, hull, part, edge, window, view, span, paint, on, pane=None, gap=0.004, both=False, smooth=40, tint=None, lift=-0.015):
        """Cuts a door out of `hull` with its window, and returns what is left. `span` is how deep it cuts."""
        a, b = span
        leaf = boolean(hull.copy(), prism(grown(edge, -gap), view, a, b), "INTERSECT")
        if window:
            leaf = boolean(leaf, prism(window, view, a - 0.2, b + 0.2))
        name = part + "L" if both else part
        q = Piece(leaf, mat="paint.gloss", node=self.node(name), smooth=smooth, paint=paint)
        coach.pieces.append(q)
        if both:
            r = q.mirror()
            r.node = self.node(part + "R")
            coach.pieces.append(r)
        if window:
            self.window(part + "Glass", window, "side" if view == "side" else ("front" if b > 0 else "back"), on, part, both, tint, lift, right=view == "side" and b < 0)
        hull = boolean(hull, prism(grown(edge, gap), view, a, b))
        if both:
            other = [(-x, y) for x, y in edge] if view == "front" else edge
            hull = boolean(hull, prism(grown(other, gap), view, *((a, b) if view == "front" else (-b, -a))))
        return hull

    def window(self, name, outline, view, on, part="-", both=False, tint=None, lift=-0.015, right=False, frame=0.028):
        """Pane and rubber of a hole that is already cut. `right`: on the -X side only."""
        sheet, rim = project(outline, view, lift, 0.25, on=on), line(outline, view, frame, 0.006, True, 0.08, on=on)
        if right:
            for bm in (sheet, rim):
                bm.transform(Matrix.Diagonal((-1, 1, 1, 1)))
                bmesh.ops.reverse_faces(bm, faces=bm.faces)
                bm.normal_update()
        self.pane(name, sheet, part, tint, both)
        self.add(rim, RUBBER, part=part, both=both)

    def words(self, text, size, z, y, color, wide=1.0, part="-", on=None, mat="plain", lift=0.004):
        """Letters that read well on both sides."""
        for s in (1, -1):
            bm = letters(text, size, (0, 0), wide)
            bm.transform(Matrix.Diagonal((-1, 1, 1, 1)) if s > 0 else Matrix.Identity(4))
            bm.transform(Matrix.Translation(V((z, y, 0))))
            p = Piece(project(bm, "side", lift, on=on), color=color, mat=mat, node=self.node(part + "L" if part != "-" else part))
            if s < 0:
                p = p.mirror()
                p.node = self.node(part + "R" if part != "-" else part)
            coach.pieces.append(p)

    def save(self, out, reach=0.35, dark=0.30, count=40):
        write(out / f"{self.name.lower()}.glb", gathered(coach.pieces), self.pivots, reach=reach, dark=dark, count=int(os.environ.get("RAYS", count)))  # RAYS=6 for a quick look
        (out / f"{self.name.lower()}.txt").write_text("\n".join(self.lines) + "\n", newline="\n")


# --- What the cabins of the vehicles share
def seat(kit, at, width=0.50, color=srgb(0x2A2B2E), back=0.62, tilt=-14, head=True, mat="cloth", yaw=0):
    """A seat that looks to +Z; `at` is the middle of its base, on the floor."""
    put = Matrix.Translation(V(at)) @ rot("y", yaw)
    parts = [box((width, 0.15, 0.50), (0, 0.32, 0.03), 0.05, 3)]
    b = box((width * 0.96, back, 0.13), (0, back / 2, 0), 0.05, 3)
    b.transform(Matrix.Translation(V((0, 0.34, -0.20))) @ rot("x", tilt))
    parts.append(b)
    for s in (-1, 1):
        for size, p in (((0.07, 0.17, 0.46), (s * (width / 2 - 0.035), 0.335, 0.04)),):
            parts.append(box(size, p, 0.03, 2))
    if head:
        h = box((0.26, 0.17, 0.09), (0, back + 0.13, 0), 0.04, 3)
        h.transform(Matrix.Translation(V((0, 0.34, -0.20))) @ rot("x", tilt))
        parts.append(h)
    for bm in parts:
        bm.transform(put)
        kit.add(bm, color, mat)
    base = box((width * 0.7, 0.24, 0.40), (0, 0.12, 0), 0.01)
    base.transform(put)
    kit.add(base, srgb(0x0C0C0D))


def steering(kit, at, tilt=-62, r=0.19):
    m = Matrix.Translation(V(at)) @ rot("x", tilt)
    ring = [(r * math.cos(a), r * math.sin(a), 0) for a in np.linspace(0, math.tau, 33)]
    for bm, c in ((tube(ring, 0.014, 8), srgb(0x0A0A0B)), (box((0.15, 0.10, 0.045), (0, 0, -0.01), 0.03, 3), srgb(0x101012)), (box((2 * r, 0.028, 0.016), (0, 0, -0.005), 0.006), srgb(0x101012)), (rod((0, 0, 0), (0, 0, -0.42), 0.032, 12), srgb(0x0C0C0D))):
        bm.transform(m @ rot("y", 180) if c == srgb(0x0C0C0D) and False else m)
        kit.add(bm, c)


def big_wheel(kit, name, r, wide, hub, twin=False, sides=40):
    """Wheel of a truck, centered, looking to +X. `twin` is the pair of the rear axle."""
    node, w = kit.node(name), wide / 2
    for off in ((0.0, -wide * 1.12) if twin else (0.0,)):
        tire = [(-w * 0.8, r * 0.60), (-w, r * 0.72), (-w, r * 0.90), (-w * 0.86, r * 0.985), (w * 0.86, r * 0.985), (w, r * 0.90), (w, r * 0.72), (w * 0.8, r * 0.60)]
        coach.pieces.append(Piece(lathe([(d + 0.5, q) for d, q in tire], (off - 0.5, 0, 0), (off + 0.5, 0, 0), sides, False), color=RUBBER, mat="plain.rubber", node=node, smooth=30))
        for k in range(sides):
            for s in (-1, 1):
                b = box((w * 0.92, r * 0.03, r * 0.085), (off + s * w * 0.47, r * 0.985, 0))
                b.transform(rot("x", (k + s * 0.25) * 360 / sides))
                coach.pieces.append(Piece(b, color=srgb(0x0B0B0C), node=node))
        if off:
            coach.pieces.append(Piece(rod((off - w * 0.7, 0, 0), (off - w * 0.4, 0, 0), r * 0.62, 24), color=srgb(0x1A1B1C), node=node))
    deep = -w * 0.55 if twin else w * 0.62
    rim = [(w * 0.80, r * 0.62), (w * 0.86, r * 0.60), (w * 0.72, r * 0.555), (deep * 0.6 + w * 0.2, r * 0.52), (deep, r * 0.47), (deep, r * 0.24), (deep + 0.02, r * 0.22)]
    face = lathe([(d + 0.5, q) for d, q in rim], (-0.5, 0, 0), (0.5, 0, 0), sides, False)
    if sum(f.normal.x * f.calc_area() for f in face.faces) < 0:
        bmesh.ops.reverse_faces(face, faces=face.faces)
    add(face, hub, "gunmetal.chrome", 40, node=node)
    add(lathe([(0, r * 0.23), (0.04, r * 0.215), (0.10, r * 0.17), (0.115, 0.0)], (deep + 0.01, 0, 0), (deep + 1, 0, 0), 24, False), hub, "gunmetal.chrome", 50, node=node)
    for k in range(10):
        a = math.tau * k / 10
        at = V((deep, r * 0.35 * math.cos(a), r * 0.35 * math.sin(a)))
        add(rod(at, at + V((0.032, 0, 0)), r * 0.035, 6), srgb(0xB5BABF), "gunmetal.chrome", node=node)
        a += math.tau / 20
        at = V((deep + 0.003, r * 0.42 * math.cos(a), r * 0.42 * math.sin(a)))
        add(rod(at, at + V((0.002, 0, 0)), r * 0.042, 12), srgb(0x050505), node=node)


def bent(bm, f):
    for v in bm.verts:
        v.co = V(f(*v.co))
    outward(bm)
    return bm


def gauges(kit, at, wide=0.34, turn=0):
    """Clocks that light up, on a plate that looks to the driver (-Z)."""
    m = Matrix.Translation(V(at)) @ rot("y", 180 + turn) @ rot("x", -12)
    plate_ = box((wide, 0.13, 0.02), (0, 0, 0), 0.02)
    plate_.transform(m)
    kit.add(plate_, srgb(0x050506))
    for x, r in ((-wide * 0.25, 0.048), (wide * 0.18, 0.048), (wide * 0.40, 0.024)):
        dial = lathe([(0, r), (0.001, r * 0.93), (0.001, 0)], (x, 0, 0.011), (x, 0, 0.02), 20, False)
        dial.transform(m)
        kit.add(dial, srgb(0x15202A), "gunmetal")
        for k in range(9):
            a = math.radians(220 - k * 32)
            t = box((r * 0.22, 0.004, 0.002), (0, 0, 0))
            t.transform(m @ Matrix.Translation(V((x + r * 0.78 * math.cos(a), r * 0.78 * math.sin(a), 0.014))) @ rot("z", math.degrees(a)))
            kit.add(t, srgb(0xD8E8E0), "resin.glow", ao=0)
        n = box((r * 0.7, 0.005, 0.003), (r * 0.3, 0, 0))
        n.transform(m @ Matrix.Translation(V((x, 0, 0.0155))) @ rot("z", 160))
        kit.add(n, srgb(0xE8481C), "resin.glow", ao=0)
