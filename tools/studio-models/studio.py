"""Writes the JSON files that `wiel_studio sculpt` reads. Plain Python, without Blender nor a GPU.

The functions with the name of a shape return its JSON; `Model` gathers the parts, the looks and the plan."""

import json
import math
from pathlib import Path

ROOT = Path(__file__).parents[2]


# --- Fields
def ball(at, r):
    return {"op": "ball", "at": list(at), "r": list(r) if isinstance(r, (tuple, list)) else r}


def limb(a, b, ra, rb=None, flat=None):
    d = {"op": "limb", "a": list(a), "b": list(b), "ra": ra, "rb": ra if rb is None else rb}
    return {**d, "flat": list(flat)} if flat else d


def brick(at, half, r=0.0, turn=(0, 0, 0)):
    return {"op": "brick", "at": list(at), "half": list(half), "round": r, "turn": list(turn)}


def rod(a, b, r, round_=0.0):
    return {"op": "rod", "a": list(a), "b": list(b), "r": r, "round": round_}


def slab(outline, view, a, b, round_=0.0):
    return {"op": "slab", "outline": [list(p) for p in outline], "view": view, "from": min(a, b), "to": max(a, b), "round": round_}


def thread(points, r):
    return {"op": "thread", "points": [list(p) for p in points], "r": r}


def f(expr, level=False):
    return {"op": "formula", "expr": expr, "level": level}


def flatten(shapes):
    out = []
    for s in shapes:
        out += flatten(s) if isinstance(s, (list, tuple)) else [s]
    return out


def join(*of, k=0.0):
    return {"op": "join", "of": flatten(of), "k": k}


def meet(*of, k=0.0):
    return {"op": "meet", "of": flatten(of), "k": k}


def carve(of, *tools, k=0.0):
    return {"op": "carve", "of": of, "tools": flatten(tools), "k": k}


def grow(of, by):
    return {"op": "grow", "of": of, "by": by}


def shell(of, thick):
    return {"op": "shell", "of": of, "thick": thick}


def both(of):
    return {"op": "both", "of": of}


def put(of, at=(0, 0, 0), turn=(0, 0, 0), scale=1.0):
    return {"op": "place", "of": of, "at": list(at), "turn": list(turn), "scale": scale}


def moved(of, m):
    return {"op": "place", "of": of, "matrix": flat(m)}


def relief(of, expr):
    return {"op": "relief", "of": of, "expr": expr}


def cached(of, cell, lo, hi):
    return {"op": "cached", "of": of, "cell": cell, "lo": list(lo), "hi": list(hi)}


def use(name):
    return {"op": "use", "name": name}


# --- Matrices, as lists of rows
def mul(*ms):
    out = ms[0]
    for m in ms[1:]:
        out = [[sum(out[i][k] * m[k][j] for k in range(4)) for j in range(4)] for i in range(4)]
    return out


def shift(x, y, z):
    return [[1, 0, 0, x], [0, 1, 0, y], [0, 0, 1, z], [0, 0, 0, 1]]


def size(k):
    return [[k, 0, 0, 0], [0, k, 0, 0], [0, 0, k, 0], [0, 0, 0, 1]]


def rot(axis, degrees):
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return {
        "x": [[1, 0, 0, 0], [0, c, -s, 0], [0, s, c, 0], [0, 0, 0, 1]],
        "y": [[c, 0, s, 0], [0, 1, 0, 0], [-s, 0, c, 0], [0, 0, 0, 1]],
        "z": [[c, -s, 0, 0], [s, c, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]],
    }[axis]


def flat(m):
    """Column by column."""
    return [m[i][j] for j in range(4) for i in range(4)]


def at(m, p):
    return tuple(sum(m[i][j] * (*p, 1)[j] for j in range(4)) for i in range(3))


def frame(origin, x, y, z):
    return [[x[i], y[i], z[i], origin[i]] for i in range(3)] + [[0, 0, 0, 1]]


def dot(a, b):
    return sum(p * q for p, q in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    n = math.sqrt(dot(a, a))
    return tuple(p / n for p in a)


# --- Flat drawings
def arc(center, r, a, b, n=16):
    return [(center[0] + r * math.cos(math.radians(a + (b - a) * i / n)), center[1] + r * math.sin(math.radians(a + (b - a) * i / n))) for i in range(n + 1)]


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def grown(points, d):
    """An outline moved `d` meters outside."""
    area = sum(points[i - 1][0] * p[1] - p[0] * points[i - 1][1] for i, p in enumerate(points))
    s, out = (1 if area > 0 else -1), []
    for i, p in enumerate(points):
        a, b = points[i - 1], points[(i + 1) % len(points)]
        n1, n2 = [(q[1] / max(1e-9, math.hypot(*q)), -q[0] / max(1e-9, math.hypot(*q))) for q in ((p[0] - a[0], p[1] - a[1]), (b[0] - p[0], b[1] - p[1]))]
        m = (n1[0] + n2[0], n1[1] + n2[1])
        k = 2 / max(m[0] ** 2 + m[1] ** 2, 0.5)
        out.append((p[0] + m[0] * k * d * s, p[1] + m[1] * k * d * s))
    return out


def layer(color=None, mask=None, tone=None, rough=None, tint=None):
    return {k: v for k, v in dict(color=color, mask=mask, tone=tone, rough=rough, tint=tint).items() if v is not None}


class Model:
    def __init__(self, name, kind, **more):
        self.doc = {"name": name, "kind": kind, "curves": {}, "fields": [], "looks": {}, "parts": [], **more}
        self.plain = {}
        if kind == "kit":
            self.doc["plan"], self.doc["pivots"] = [], {}

    def curve(self, name, *knots):
        self.doc["curves"][name] = [list(k) for k in knots]

    def field(self, name, shape):
        self.doc["fields"].append([name, shape])
        return use(name)

    def look(self, name, base, *layers, rough=0.85, lets="", field=None):
        self.doc["looks"][name] = dict(base=base, rough=rough, lets=lets, field=field, layers=list(layers))
        return name

    def add(self, source, look, m=None, **kw):
        if look.startswith("#"):  # a color alone
            look = self.look("c" + look[1:], look)
        if m is not None:
            kw["matrix"] = flat(m)
        self.doc["parts"].append({"source": source, "look": look, **kw})

    def solid(self, shape, look, cell, m=None, sharp=True, reach=4.0, **kw):
        self.add({"from": "field", "shape": shape, "cell": cell, "sharp": sharp, "reach": reach}, look, m, **kw)

    def box(self, size_, look, at_=(0, 0, 0), r=0.0, turn=None, segments=2, m=None, **kw):
        here = shift(*at_) if turn is None else mul(shift(*at_), turn)
        self.add({"from": "box", "size": list(size_), "round": r, "segments": segments}, look, here if m is None else mul(m, here), **kw)

    def rod(self, a, b, r, look, sides=16, r2=None, **kw):
        self.add({"from": "lathe", "profile": [[0, 0], [0, r], [1, r if r2 is None else r2], [1, 0]], "a": list(a), "b": list(b), "sides": sides}, look, **kw)

    def lathe(self, profile, a, b, look, sides=24, **kw):
        self.add({"from": "lathe", "profile": [list(p) for p in profile], "a": list(a), "b": list(b), "sides": sides}, look, **kw)

    def tube(self, points, r, look, sides=8, steps=3, **kw):
        self.add({"from": "tube", "points": [list(p) for p in points], "r": r, "sides": sides, "steps": steps}, look, **kw)

    def prism(self, outline, view, a, b, look, corner=0.0, **kw):
        self.add({"from": "prism", "outline": [list(p) for p in outline], "view": view, "a": a, "b": b, "corner": corner}, look, **kw)

    def decal(self, outlines, view, on, look, corner=0.0, lift=0.003, step=0.05, eye=4.0, **kw):
        if isinstance(outlines[0][0], (int, float)):
            outlines = [outlines]
        self.add({"from": "decal", "outlines": [[list(p) for p in o] for o in outlines], "view": view, "on": on, "corner": corner, "lift": lift, "step": step, "eye": eye}, look, **kw)

    def line(self, paths, view, on, look, wide=0.007, closed=False, corner=0.0, lift=0.0025, step=0.05, eye=4.0, **kw):
        if isinstance(paths[0][0], (int, float)):
            paths = [paths]
        self.add({"from": "line", "paths": [[list(p) for p in o] for o in paths], "wide": wide, "closed": closed, "view": view, "on": on, "corner": corner, "lift": lift, "step": step, "eye": eye}, look, **kw)

    def text(self, words, tall, look, at_=(0, 0), view="front", on=None, wide=1.0, flip=False, lift=0.004, eye=4.0, m=None, **kw):
        s = {"from": "text", "words": words, "tall": tall, "at": list(at_), "wide": wide, "flip": flip, "view": view, "lift": lift, "eye": eye}
        self.add({**s, "on": on} if on else s, look, m, **kw)

    # --- The plan of a kit
    def plan(self, *words):
        self.doc["plan"].append(" ".join(f"{w:.4g}" if isinstance(w, float) else str(w) for w in words))

    def door(self, name, pivot, degrees, axis=(0, 1, 0)):
        self.doc["pivots"][name] = list(pivot)
        self.plan("part", name, *map(float, pivot), *axis, degrees)

    def doors(self, name, pivot, degrees):
        """One on each side: `nameL` is at x > 0."""
        x, y, z = pivot
        self.door(name + "L", (x, y, z), -degrees)
        self.door(name + "R", (-x, y, z), degrees)

    def pane(self, name, part="-"):
        """Tells that the node `name` is glass that goes with `part`."""
        if part != "-":
            self.doc["pivots"][name] = self.doc["pivots"][part]
        self.plan("pane", name, part)

    def stop(self, part, lo, hi):
        self.plan("solid", part, *map(float, lo), *map(float, hi))

    def save(self, file):
        folder = ROOT / "target" / "studio-models"
        folder.mkdir(parents=True, exist_ok=True)
        (folder / f"{file}.json").write_text(json.dumps(self.doc), encoding="utf-8")


# --- What vehicles share
RUBBER, DARK, CHROME, STEEL = "#17181A", "#0B0C0D", "#C8CCD0", "#8E949A"


def seat(m, base, color, wide=0.52, back=0.60, tilt=-14, head=True, material="cloth", turn=0):
    """A seat that looks to +Z; `base` is the middle of its foot, on the floor."""
    here = mul(shift(*base), rot("y", turn))
    w = wide / 2
    cushion = join(brick((0, 0.315, 0.05), (w * 0.72, 0.070, 0.25), 0.055), both(brick((w * 0.82, 0.335, 0.05), (w * 0.20, 0.085, 0.245), 0.050)), k=0.03)
    rest = join(brick((0, back * 0.52, 0), (w * 0.66, back * 0.47, 0.055), 0.05), both(brick((w * 0.76, back * 0.44, 0.022), (w * 0.20, back * 0.40, 0.070), 0.05)), both(brick((w * 0.45, back * 0.90, 0), (w * 0.38, back * 0.12, 0.050), 0.045)), k=0.035)
    parts = [cushion, put(rest, (0, 0.33, -0.21), (tilt, 0, 0))]
    if head:
        parts.append(put(join(brick((0, back + 0.155, 0.012), (0.125, 0.085, 0.045), 0.04), both(limb((0.055, back - 0.02, 0), (0.055, back + 0.12, 0), 0.007)), k=0.006), (0, 0.33, -0.21), (tilt, 0, 0)))
    look = m.look(f"seat{color[1:]}", color, layer(tone="1 - 0.45*line(abs(lx) - %.4f, 0.004)*(ly > 0.3)" % (w * 0.60)), layer(tone="1 + noise(160, 2)*0.10"))
    m.solid(join(*parts, k=0.012), look, 0.013, here, faces=1500, error=0.006, material=material, smooth=60, ao=0.8)
    m.box((wide * 0.72, 0.23, 0.42), "#0C0C0D", (0, 0.12, 0.02), 0.01, m=here)


def wheel_look(m):
    m.look("tire", RUBBER, layer(tone="1 + noise(60, 2)*0.10"), layer("#26241F", "clamp(noise(9, 2)*0.5, 0, 0.4)"))


def gauges(m, here, wide=0.34):
    """Clocks that light up, on a plate that looks to +Z of `here`."""
    m.box((wide, 0.13, 0.02), "#050506", (0, 0, 0), 0.009, m=here)
    for x, r in ((-wide * 0.25, 0.050), (wide * 0.16, 0.050), (wide * 0.40, 0.026)):
        m.lathe([(0, r * 1.06), (1, r * 1.06), (1, r * 0.98), (0.4, r * 0.94), (0.4, 0)], (x, 0, 0.010), (x, 0, 0.017), "#3A3D40", 24, material="gunmetal.chrome", matrix=flat(here))
        for k in range(11):
            a = 220 - k * 26
            tick = mul(here, shift(x, 0, 0.0135), rot("z", a), shift(r * 0.78, 0, 0))
            m.box((r * (0.24 if k % 5 == 0 else 0.13), 0.003, 0.001), "#D8E8E0", m=tick, material="resin.glow", ao=0)
        m.box((r * 0.72, 0.004, 0.002), "#E8481C", m=mul(here, shift(x, 0, 0.015), rot("z", 150), shift(r * 0.28, 0, 0)), material="resin.glow", ao=0)


def steering(m, at_, tilt=-62, r=0.19):
    here = mul(shift(*at_), rot("x", tilt))
    ring = f("hypot(hypot(x, y) - %.3f, z) - 0.0145" % r)
    spokes = [brick((s * r * 0.5, 0.012, -0.004), (r * 0.5, 0.016, 0.007), 0.006) for s in (-1, 1)] + [brick((0, -r * 0.5, -0.004), (0.020, r * 0.5, 0.007), 0.006)]
    m.solid(join(ring, join(*spokes, brick((0, 0, -0.006), (0.072, 0.058, 0.026), 0.022), k=0.02), k=0.012), "#101012", 0.0055, here, faces=1400, error=0.002, reach=0.4, smooth=60)
    m.rod((0, 0, -0.01), (0, 0, -0.42), 0.034, "#0C0C0D", 14, matrix=flat(here))


def soft(points, r=0.045):
    """Corners a little round, as `corner` does."""
    out = []
    for i, p in enumerate(points):
        a, b = points[i - 1], points[(i + 1) % len(points)]
        k = [min(r, math.dist(p, q) * 0.45) / math.dist(p, q) for q in (a, b)]
        s, e = [(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t) for q, t in zip((a, b), k)]
        for j in range(5):
            t = j / 4
            out.append(tuple((1 - t) ** 2 * s[c] + 2 * t * (1 - t) * p[c] + t * t * e[c] for c in (0, 1)))
    return out


def clipped(points, x0, y0, x1, y1):
    """The part of an outline without hollows that is inside of a rectangle."""
    for axis, limit, sign in ((0, x0, 1), (0, x1, -1), (1, y0, 1), (1, y1, -1)):
        out = []
        for i, b in enumerate(points):
            a = points[i - 1]
            da, db = (a[axis] - limit) * sign, (b[axis] - limit) * sign
            if (da >= 0) != (db >= 0):
                t = da / (da - db)
                out.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
            if db >= 0:
                out.append(b)
        points = out
    return points
