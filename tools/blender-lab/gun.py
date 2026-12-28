"""A firearm traced over the photograph of its side.

Shapes are given in pixels of the photograph (x to the right, y down) with their thickness in
millimeters. `Gun` turns them into meters: barrel along +Z, right side at -X, with the muzzle where
`WeaponKind::muzzle_local` of the game has it."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from lab import *

MM = 0.001


def speck(base, dark, light, scale=70):
    """Metal or plastic with a little wear."""
    a, b, c = srgb(base), srgb(dark), srgb(light)

    def paint(p, n):
        k = noise(p, scale) * 0.5 + noise(p, scale * 4, 2) * 0.3
        return mix(mix(a, b, 0.45 - k), c, max(0.0, k - 0.36) * 1.1)

    return paint


def soft(pts, most):
    """Rounds the gentle corners of an outline, those of a curve drawn with few points; the square ones stay."""
    for _ in range(2):
        out, n = [], len(pts)
        for i in range(n):
            a, b, c = (np.array(pts[(i + k) % n], float) for k in (-1, 0, 1))
            u, v = b - a, c - b
            lu, lv = np.linalg.norm(u), np.linalg.norm(v)
            turn = math.degrees(math.acos(float(np.clip(u @ v / (lu * lv + 1e-9), -1, 1))))
            if 9 < turn < 68:
                d = min(0.3 * lu, 0.3 * lv, most)
                out += [tuple(b - u / lu * d), tuple(b + v / lv * d)]
            else:
                out.append(tuple(b))
        pts = out
    return pts


def curve(pts, n=3):
    """More points between those of a bent rod (Catmull-Rom)."""
    if len(pts) < 4:
        return pts
    q = [np.array(p, float) for p in pts]
    q = [2 * q[0] - q[1]] + q + [2 * q[-1] - q[-2]]
    out = []
    for a, b, c, d in zip(q, q[1:], q[2:], q[3:]):
        for i in range(n):
            t = i / n
            out.append(tuple(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3)))
    return out + [tuple(q[-2])]


def walnut(base, ring_, dark):
    a, b, c = srgb(base), srgb(ring_), srgb(dark)

    def paint(p, n):
        ring = math.sin(p.y * 520 + p.x * 260 + noise((p.x * 3, p.y * 3, p.z * 0.35), 26) * 7)
        streak = noise((p.x * 9, p.y * 9, p.z * 0.5), 55)
        return mix(mix(a, b, 0.5 + 0.22 * ring + 0.5 * streak), c, max(0.0, streak) * 0.5)

    return paint


LOOK = {
    "steel": (speck(0x5C6066, 0x3A3D42, 0xA5AAB0), "gunmetal"),  # phosphated
    "blue": (speck(0x4B4E54, 0x303338, 0x9A9EA4), "gunmetal"),
    "dark": (speck(0x36393E, 0x232528, 0x63676D), "gunmetal"),
    "bright": (speck(0xB9BCC0, 0x8E9297, 0xE4E6E8), "gunmetal.chrome"),
    "bolt": (speck(0x74777B, 0x585B5F, 0x9EA1A5), "gunmetal"),
    "alloy": (speck(0x4F5359, 0x3A3D42, 0x82878D), "gunmetal"),
    "poly": (speck(0x37393C, 0x28292C, 0x505357), "plain.rubber"),
    "olive": (speck(0x4A4E35, 0x33371F, 0x6E7354), "plain.rubber"),
    "tan": (speck(0x9C8462, 0x7D6849, 0xBBA583), "plain.rubber"),
    "walnut": (walnut(0x5A3F28, 0x785A3C, 0x3A281A), "wood.gloss"),
    "red": (walnut(0x603622, 0x7C4A31, 0x3C2217), "wood.gloss"),
    "beech": (walnut(0x7A5A38, 0x9C784D, 0x584026), "wood.gloss"),
    "bakelite": (speck(0x3A1B14, 0x24100C, 0x5A2F22), "resin.gloss"),
    "brass": (speck(0xB08A45, 0x86652C, 0xD9BA78), "gunmetal.chrome"),
    "canvas": (speck(0x5C6141, 0x474B30, 0x757A58, 40), "cloth"),
    "void": (lambda p, n: (0.004, 0.004, 0.004), "plain.rubber"),
    "glass": (lambda p, n: (0.02, 0.035, 0.06), "resin.glass"),
    "lens": (lambda p, n: (0.09, 0.015, 0.02), "resin.glass"),
    "red_paint": (lambda p, n: srgb(0xB3271E), "paint.gloss"),
    "white_paint": (lambda p, n: srgb(0xD8D6CE), "paint.gloss"),
    "glow_red": (lambda p, n: (1.0, 0.06, 0.03), "resin.glow"),
    "glow_blue": (lambda p, n: (0.10, 0.55, 1.0), "resin.glow"),
}


class Gun:
    def __init__(self, node, muzzle, anchor, scale, facing=1, tilt=0.0):
        self.node, self.m, self.a, self.k, self.f = node, muzzle, anchor, scale, facing
        self.c, self.s_ = math.cos(math.radians(tilt)), math.sin(math.radians(tilt))
        self.pieces = []
        self.sight = None  # pixel on the line of the sights
        self.palm = None  # where the left hand holds it: meters from the grip

    def zy(self, x, y):
        dx, dy = (x - self.m[0]) * self.f, y - self.m[1]
        u, w = dx * self.c - dy * self.s_, dx * self.s_ + dy * self.c
        return self.a[1] + u * self.k, self.a[0] - w * self.k

    def p(self, x, y, side=0.0):
        """Point of the photograph, `side` millimeters to the left."""
        z, h = self.zy(x, y)
        return (side * MM, h, z)

    def add(self, bm, look="steel", smooth=35):
        paint, mat = LOOK[look]
        self.pieces.append(Piece(bm, paint=paint, mat=mat, smooth=smooth, node=self.node))
        return bm

    def plate(self, pts, half, r=0.8, x=0.0, seg=2):
        pts = [self.zy(*q) for q in pts]
        return slab(soft(pts, 0.012) if r >= 1.2 else pts, half * MM, r * MM, seg, x * MM)

    def s(self, pts, half, look="steel", r=0.8, x=0.0, seg=2, cut=()):
        """A plate seen from its side, with the holes of `cut` through it."""
        bm = self.plate(pts, half, 0 if cut else r, x, seg)
        for tool in cut:
            bm = boolean(bm, tool)
        if cut and r:
            bm = bevel(bm, r * MM, 1, 40)
        return self.add(bm, look)

    def both(self, pts, half, look="steel", r=0.4, x=10.0):
        for s in (-1, 1):
            self.s(pts, half, look, r, x * s)

    def rect(self, x0, y0, x1, y1, half, look="steel", r=0.6, x=0.0):
        return self.s([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], half, look, r, x)

    def turned(self, y, prof, look="steel", sides=20, y2=None):
        """Something round along the barrel: `prof` is [(x, radius in mm)]."""
        prof = sorted(prof, key=lambda q: -self.zy(q[0], y)[0])
        if y2 is None:  # along the barrel, that the photograph may show leaning
            y2 = y - (prof[-1][0] - prof[0][0]) * self.f * self.s_ / self.c
        x0, x1 = prof[0][0], prof[-1][0]
        a, b = self.p(x0, y), self.p(x1, y2)
        return self.add(lathe([(abs(x - x0) * self.k, r * MM) for x, r in prof], a, b, sides), look)

    def bore(self, r):
        a = self.a
        self.add(rod((0, a[0], a[1] + 0.0004), (0, a[0], a[1] - 0.004), r * MM, 14), "void")

    def hole(self, x, y, r, half=60):
        return rod(self.p(x, y, -half), self.p(x, y, half), r * MM, 12)

    def slot(self, x0, x1, y, r, half=60):
        d = r * MM / self.k * 0.7
        return self.plate([(x0 + d, y - r * MM / self.k), (x1 - d, y - r * MM / self.k), (x1, y), (x1 - d, y + r * MM / self.k), (x0 + d, y + r * MM / self.k), (x0, y)], half, 0)

    def pins(self, list_, half, look="bright", r=2.2):
        for x, y in list_:
            self.add(lathe([(0, r * 0.8 * MM), (0.5 * MM, r * MM), (2 * half * MM - 0.5 * MM, r * MM), (2 * half * MM, r * 0.8 * MM)], self.p(x, y, -half), self.p(x, y, half), 10), look)

    def wire(self, pts, r, look="steel", flat=1.0, side=0.0, sides=6):
        self.add(tube(curve([self.p(*q[:2], q[2] if len(q) > 2 else side) for q in pts]), r * MM, sides, flat), look)

    def trigger(self, x, y, h=17, look="steel"):
        d = -self.f / self.k * MM
        self.wire([(x, y), (x - d * 1, y + h * 0.45 / self.k * MM), (x - d * 4.5, y + h / self.k * MM)], 2.6, look)

    def rail(self, x0, x1, y, half=10.5, up=1, look="alloy"):
        """Picatinny rail with its teeth."""
        q = MM / self.k
        x0, x1 = sorted((x0, x1))
        self.rect(x0, y, x1, y + up * 3 * q, half * 0.75, look, 0.2)
        n = max(2, int((x1 - x0) / (10 * q)))
        for i in range(n):
            x = x0 + (x1 - x0) * (i + 0.24) / n
            self.rect(x, y - up * 3 * q, x + 5.3 * q, y + up * 0.6 * q, half, look, 0.5)

    def curved_mag(self, path, front, back, half, look="alloy", ribs=(), steps=12):
        """Magazine along `path` (points of its middle), `front` and `back` pixels to each side."""
        pts = np.array(path, float)
        t = np.linspace(0, 1, len(pts))
        co = [np.polyfit(t, pts[:, i], min(len(pts) - 1, 2)) for i in (0, 1)]
        at = lambda k: np.array([np.polyval(c, k) for c in co])

        def sweep(f, b, h, k0, k1, n, r):
            bm, rings = bmesh.new(), []
            for i in range(n + 1):
                k = k0 + (k1 - k0) * i / n
                c, d = at(k), at(k + 0.01) - at(k - 0.01)
                d /= np.linalg.norm(d)
                across = np.array([d[1], -d[0]])
                rings.append([bm.verts.new(self.p(*(c + across * u), sx * h)) for u, sx in ((f, -1), (b, -1), (b, 1), (f, 1))])
            for a, b_ in zip(rings, rings[1:]):
                for i in range(4):
                    bm.faces.new((a[i], a[(i + 1) % 4], b_[(i + 1) % 4], b_[i]))
            bm.faces.new(rings[0][::-1])
            bm.faces.new(rings[-1])
            outward(bm)
            return bevel(bm, r * MM, 2, 40)

        self.add(sweep(front, back, half, 0, 1, steps, 1.6), look)
        w = abs(back - front)
        for u in ribs:
            m = front + (back - front) * u
            self.add(sweep(m - w * 0.05, m + w * 0.05, half + 1.2, 0.14, 0.86, steps, 0.6), look)
        e = w * 0.05 * (1 if back > front else -1)
        self.add(sweep(front - e, back + e, half + 1.6, 0.955, 1.02, 1, 0.8), look)

    def stock(self, pts, half, look="walnut", r=9, shape=None, seg=4):
        """Rounded wood or plastic. `shape` is [(x, how wide)] along it."""
        bm = self.plate(pts, half, r, 0, seg)
        bm = dice(dice(bm, 0.018, "z"), 0.012, "y")
        if shape:
            xs = sorted((self.zy(x, self.m[1])[0], k) for x, k in shape)
            for v in bm.verts:
                v.co.x *= float(np.interp(v.co.z, [q[0] for q in xs], [q[1] for q in xs]))
        return self.add(bm, look, 45)

    def scope(self, y, x0, x1, tube_, bell, eye, mounts, base_y, look="dark"):
        """Telescopic sight from its front `x0` to the eye `x1`, on rings at `mounts`."""
        L = x1 - x0
        self.turned(y, [(x0, bell), (x0 + L * 0.26, bell), (x0 + L * 0.38, tube_), (x0 + L * 0.74, tube_), (x0 + L * 0.82, eye), (x1, eye)], look, 24)
        self.turned(y, [(x0 - abs(L) * 0.002 * (1 if L > 0 else -1), bell * 0.86), (x0 + L * 0.02, bell * 0.86)], "glass", 24)
        self.turned(y, [(x1 - L * 0.02, eye * 0.86), (x1 + abs(L) * 0.002 * (1 if L > 0 else -1), eye * 0.86)], "glass", 24)
        q = MM / self.k
        mid = x0 + L * 0.56
        self.add(lathe([(0, 8 * MM), (0.012, 8 * MM), (0.0125, 9 * MM), (0.021, 9 * MM), (0.022, 8 * MM)], self.p(mid, y), self.p(mid, y - (tube_ + 15) * q), 18), look)
        self.add(lathe([(0, 8 * MM), (0.012, 8 * MM), (0.0125, 9 * MM), (0.020, 9 * MM), (0.021, 8 * MM)], self.p(mid, y), self.p(mid, y, -(tube_ + 14)), 18), look)
        for x in mounts:
            self.turned(y, [(x - 8 * q, tube_ + 3), (x + 8 * q, tube_ + 3)], look, 20)
            self.rect(x - 8 * q, y + tube_ * q * 0.6, x + 8 * q, base_y, 8, look, 0.8)

    def notch(self, x0, x1, y, half=2.6):
        """Cut of a rear sight, open upwards: its floor is at `y`."""
        return self.plate([(x0, y), (x1, y), (x1, y - 60 * MM / self.k), (x0, y - 60 * MM / self.k)], half, 0)

    def dot(self, y, x, base_y, r=17, long=70, look="dark"):
        """Red dot sight: a tube to look through, on its mount."""
        c, L = V(self.p(x, y)), V((0, 0, long * MM / 2))
        bm = lathe([(0, r * MM), (0.012, r * MM), (0.014, (r - 2) * MM), (long * MM - 0.014, (r - 2) * MM), (long * MM - 0.012, r * MM), (long * MM, r * MM)], c + L, c - L, 24)
        self.add(boolean(bm, rod(c + L * 2, c - L * 2, (r - 3.2) * MM, 20)), look)
        self.add(rod(c + L * 0.7, c + L * 0.7 + V((0, 0, 0.0004)), 0.55 * MM, 8), "glow_red")
        for d in (V((0, 1, 0)), V((-1, 0, 0))):
            self.add(lathe([(0, 7 * MM), (0.010, 7 * MM), (0.011, 6 * MM)], c + d * (r - 3) * MM, c + d * (r + 8) * MM, 14), look)
        h = c.y - self.zy(x, base_y)[1] - (r - 3) * MM
        self.add(box((0.018, h, 0.036), c - V((0, (r - 3) * MM + h / 2, 0)), 0.0012), look)
        self.sight = (x, y)

    def bipod(self, x, y, long, spread=9, look="steel", back=0.0, folded=False):
        """Two legs from the barrel; folded, they lie along it."""
        a = self.p(x, y)
        self.rect(x - 9 * MM / self.k, y - 4 * MM / self.k, x + 9 * MM / self.k, y + 9 * MM / self.k, 11, look, 1.2)
        for s in (-1, 1):
            top = V(a) + V((s * 9 * MM, -0.004, 0))
            end = top + (V((s * 0.006, -0.010, -long)) if folded else V((s * long * math.tan(math.radians(spread)), -long, -back)))
            self.add(rod(top, top.lerp(end, 0.55), 5 * MM, 10), look)
            self.add(rod(top.lerp(end, 0.5), end, 3.6 * MM, 10), look)
            self.add(box((0.016, 0.006, 0.026), end, 0.002), look)

    def hatch(self, pts, half, step, slope, look, r=0.45):
        """Raised lines over a grip, cut where its outline ends."""
        for s in (-1, 1):
            y = min(q[1] for q in pts) + step
            while y < max(q[1] for q in pts) + 60:
                at = []
                for a, b in zip(pts, pts[1:] + pts[:1]):
                    fa, fb = a[1] - y - slope * a[0], b[1] - y - slope * b[0]
                    if fa * fb < 0:
                        k = fa / (fa - fb)
                        at.append((a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k))
                at.sort()
                if len(at) >= 2:
                    a, b = at[0], at[1]
                    m = 7 / (abs(b[0] - a[0]) + 1e-6)
                    if m < 0.4:
                        a, b = [(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) for t in (m, 1 - m)]
                        self.add(rod(self.p(*a, s * half), self.p(*b, s * half), r * MM, 5), look)
                y += step

    def report(self):
        """The numbers that `weapons.rs` needs: height of the sights and of the left palm."""
        from mathutils.bvhtree import BVHTree

        low = None
        if self.palm:
            hits = [BVHTree.FromBMesh(p.bm).ray_cast(V((0, -0.6, self.palm)), V((0, 1, 0))) for p in self.pieces]
            low = min((h[0].y for h in hits if h[0]), default=None)
        sight = self.zy(*self.sight)[1] if self.sight else None
        print(f"[lab] ANCHOR {self.node} sight {sight and round(sight, 3)} palm {low and round(low, 3)} at {self.palm}")

    def save(self, folder):
        lo = [min(v.co[i] for p in self.pieces for v in p.bm.verts) for i in range(3)]
        hi = [max(v.co[i] for p in self.pieces for v in p.bm.verts) for i in range(3)]
        self.report()
        write(folder / f"{self.node}.glb", self.pieces, reach=0.035, dark=0.28)
        print(f"[lab] {self.node}: x {lo[0]:.3f}..{hi[0]:.3f} y {lo[1]:.3f}..{hi[1]:.3f} z {lo[2]:.3f}..{hi[2]:.3f}")
