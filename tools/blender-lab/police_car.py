"""Police sedan with the proportions of a full-size American sedan of the 2000s, from photographs:
5.39 x 1.98 m, 2.91 m between axles. The body is a surface of functions; everything that is stuck
to it (glass, lamps, doors, letters) is projected onto it, so it follows its curves."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from lab import *

out = start()
AXLES, TRACK, TIRE = (1.70, -1.21), 0.80, 0.345
NOSE, TAIL = 2.68, -2.71

BLACK, WHITE, RUBBER = srgb(0x0E1116), srgb(0xE6E8EA), srgb(0x17181A)
CHROME, GLASS = srgb(0xC8CCD0), srgb(0x0B1013)


def curve(*knots):
    """Smooth function through (x, y) points that does not overshoot."""
    k = np.array(sorted(knots), float)
    x, y = k[:, 0], k[:, 1]
    d = np.diff(y) / np.diff(x)
    m = np.concatenate([[d[0]], [0 if a * b <= 0 else 2 * a * b / (a + b) for a, b in zip(d, d[1:])], [d[-1]]])

    def f(v):
        v = min(max(v, x[0]), x[-1])
        i = min(int(np.searchsorted(x, v, "right")) - 1, len(x) - 2)
        h = x[i + 1] - x[i]
        t = (v - x[i]) / h
        return (2 * t**3 - 3 * t**2 + 1) * y[i] + (t**3 - 2 * t**2 + t) * h * m[i] + (3 * t**2 - 2 * t**3) * y[i + 1] + (t**3 - t**2) * h * m[i + 1]

    return f


half = curve((TAIL, 0.86), (-2.55, 0.915), (-2.1, 0.955), (-1.2, 0.985), (0, 0.99), (1.2, 0.985), (1.9, 0.955), (2.4, 0.905), (NOSE, 0.85))
top = curve((TAIL, 0.93), (-2.62, 0.985), (-2.45, 1.015), (-1.8, 1.045), (-1.2, 1.03), (0.9, 0.985), (1.2, 0.965), (1.9, 0.885), (2.4, 0.795), (2.6, 0.745), (NOSE, 0.70))
low = curve((TAIL, 0.36), (-2.4, 0.30), (-1.6, 0.25), (0, 0.235), (1.6, 0.235), (2.4, 0.235), (NOSE, 0.27))
crown = curve((TAIL, 0.02), (-1.8, 0.035), (0, 0.03), (1.4, 0.055), (2.3, 0.045), (NOSE, 0.02))


def section(z):
    """Half of a cross-section, from the middle of the floor to the middle of the top."""
    w, t, b, c = half(z), top(z), low(z), crown(z)
    side = [(0.0, 0.955), (0.10, 0.978), (0.24, 0.994), (0.36, 1.0), (0.42, 1.0), (0.48, 1.0), (0.55, 1.0), (0.61, 0.999), (0.68, 0.996), (0.76, 0.988), (0.85, 0.972), (0.915, 0.950), (0.955, 0.925), (0.982, 0.89), (1.0, 0.84)]
    pts = [(0, b), (w * 0.6, b), (w * 0.90, b + 0.005)]
    shoulder = t - c * 0.75
    pts += [(w * k, b + 0.025 + (shoulder - b - 0.025) * s) for s, k in side]
    for u in (0.76, 0.66, 0.55, 0.42, 0.28, 0.14, 0.0):
        pts.append((w * u, shoulder + (t - shoulder) * (1 - (u / 0.84) ** 2.2)))
    return pts


def bend(x, z, y=None):
    """The nose and the tail are round when seen from above."""
    k = abs(x)
    if y is not None and z > 2.3:  # the bumpers stand out
        z += 0.055 * min(1, max(0, (0.50 - y) / 0.035)) * min(1, (z - 2.3) / 0.3)
    if y is not None and z < -2.3:
        z -= 0.050 * min(1, max(0, (0.645 - y) / 0.035)) * min(1, (-2.3 - z) / 0.3)
    if z > 1.9:
        return z - 0.20 * (k / 0.9) ** 3.2 * ((z - 1.9) / 0.78) ** 1.3
    if z < -2.0:
        return z + 0.13 * (k / 0.9) ** 3.4 * ((-2.0 - z) / 0.71) ** 1.3
    return z


def shell():
    stations = sorted({*np.linspace(TAIL, NOSE, 74).tolist()})
    bm, rings = bmesh.new(), []
    for z in stations:
        right = section(z)
        loop = right + [(-x, y) for x, y in right[-2:0:-1]]
        rings.append([bm.verts.new((x, y, bend(x, z, y))) for x, y in loop])
    n = len(rings[0])
    for a, b in zip(rings, rings[1:]):
        for k in range(n):
            bm.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
    # The ends are closed by rows between both sides
    h = n // 2
    for ring, turn in ((rings[0], 1), (rings[-1], -1)):
        rows = []
        for i in range(h + 1):
            l, r = ring[i], ring[(n - i) % n]
            if l is r:
                rows.append([l])
                continue
            z0 = stations[0] if turn > 0 else stations[-1]
            row = [l]
            for j in range(1, 14):
                p = l.co.lerp(r.co, j / 14)
                row.append(bm.verts.new((p.x, p.y, bend(p.x, z0, p.y) + (0.018 if turn < 0 else -0.018) * math.sin(math.pi * i / h))))
            rows.append(row + [r])
        for a, b in zip(rows, rows[1:]):
            if len(a) == 1 or len(b) == 1:
                one, many = (a[0], b) if len(a) == 1 else (b[0], a)
                for p, q in zip(many, many[1:]):
                    bm.faces.new((one, p, q))
            else:
                for j in range(14):
                    bm.faces.new((a[j], a[j + 1], b[j + 1], b[j]))
    outward(bm)
    return bm


# The cabin: rounded rectangles that shrink towards the roof
ROOF = 1.455


def cabin():
    levels = [(0.90, 0), (0.98, 0.0), (1.004, 0.02), (1.010, 0.03), (1.05, 0.12), (1.12, 0.27), (1.19, 0.42), (1.26, 0.57), (1.33, 0.73), (1.38, 0.85), (1.41, 0.925), (1.43, 0.975), (1.444, 1.03), (1.452, 1.10)]
    bm, rings = bmesh.new(), []
    for y, k in levels:
        front, back = 1.04 - 0.86 * k, -1.90 + 0.72 * k
        if k > 0.9:
            front, back = 1.04 - 0.86 * 0.9 - (k - 0.9) * 1.6, -1.90 + 0.72 * 0.9 + (k - 0.9) * 1.5
        w = 0.835 - 0.215 * min(k, 0.9) - max(0, k - 0.9) * 0.75
        ring = []
        r = 0.16
        for cx, cz, a0 in ((w - r, front - r, 0), (-(w - r), front - r, 90), (-(w - r), back + r, 180), (w - r, back + r, 270)):
            for s in range(7):
                a = math.radians(a0 + 15 * s)
                x, z = cx + r * math.cos(a), cz + r * math.sin(a)
                ring.append((x, z))
        # Even spacing along the straight sides, and glass that bulges forward
        dense = []
        for (x0, z0), (x1, z1) in zip(ring, ring[1:] + ring[:1]):
            m = 12 if math.hypot(x1 - x0, z1 - z0) > 0.35 else 1
            dense += [(x0 + (x1 - x0) * i / m, z0 + (z1 - z0) * i / m) for i in range(m)]
        dense = [(x * (1 + 0.012 * (1 - ((z - (front + back) / 2) / (front - back) * 2) ** 2)), z + 0.10 * (1 - (x / w) ** 2) * (1 if z > (front + back) / 2 else -1) * max(0, 1 - abs(abs(z - (front + back) / 2) - (front - back) / 2) / 0.35)) for x, z in dense]
        rings.append([bm.verts.new((x, y, z)) for x, z in dense])
    n = len(rings[0])
    for a, b in zip(rings, rings[1:]):
        for k in range(n):
            bm.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
    # The roof, slightly domed
    last = rings[-1]
    mid = V((0, ROOF + 0.012, sum(v.co.z for v in last) / n))
    prev = last
    for k in (0.7, 0.35):
        inner = [bm.verts.new((v.co.x * k, ROOF + 0.012 - 0.015 * k * k, mid.z + (v.co.z - mid.z) * k)) for v in last]
        for i in range(n):
            bm.faces.new((prev[i], prev[(i + 1) % n], inner[(i + 1) % n], inner[i]))
        prev = inner
    c = bm.verts.new(mid)
    for i in range(n):
        bm.faces.new((prev[i], prev[(i + 1) % n], c))
    outward(bm)
    return bm


body, cab = shell(), cabin()
smooth_body, smooth_cab = BVHTree.FromBMesh(body), BVHTree.FromBMesh(cab)

pieces = []


def add(bm, color=None, mat="plain", smooth=35, both=False, node="LabCar", paint=None, ao=1.0):
    p = Piece(bm, color=color or BLACK, mat=mat, node=node, smooth=smooth, paint=paint, ao=ao)
    pieces.append(p)
    if both:
        pieces.append(p.mirror())


def project(points, view, lift=0.003, cells_=0.05, on=None):
    """Flat outline `points`, seen from `view` ("side", "front", "back", "top"), stuck to the body."""
    to = {"side": lambda a, b: (V((2, b, a)), V((-1, 0, 0))), "front": lambda a, b: (V((a, b, 4)), V((0, 0, -1))), "back": lambda a, b: (V((a, b, -4)), V((0, 0, 1))), "top": lambda a, b: (V((a, 3, b)), V((0, -1, 0)))}[view]
    if isinstance(points, bmesh.types.BMesh):
        bm = points
    else:
        bm = bmesh.new()
        bm.faces.new([bm.verts.new((a, b, 0)) for a, b in points])
        dice(bm, cells_, "xy")
    bmesh.ops.triangulate(bm, faces=bm.faces)
    trees = [smooth_body, smooth_cab] if on is None else [on]
    for v in list(bm.verts):
        o, d = to(v.co.x, v.co.y)
        hits = [h for h in (t.ray_cast(o, d) for t in trees) if h[0] is not None]
        if not hits:
            bm.verts.remove(v)
            continue
        h = min(hits, key=lambda h: h[3])
        v.co = h[0] - d * lift if h[1].dot(d) > -0.2 else h[0] + h[1] * lift
    d = to(0, 0)[1]
    for f in bm.faces:
        f.normal_update()
        if f.normal.dot(d) > 0:
            f.normal_flip()
    bm.normal_update()
    return bm


def line(path, view, wide=0.007, lift=0.0025, closed=False, step=0.04, on=None):
    """A thin band along `path`, projected: the gaps of the doors, moldings and stripes."""
    pts = [V((*p, 0)) for p in path] + ([V((*path[0], 0))] if closed else [])
    fine = [pts[0]]
    for a, b in zip(pts, pts[1:]):
        m = max(1, int((b - a).length / step))
        fine += [a.lerp(b, i / m) for i in range(1, m + 1)]
    bm, rows = bmesh.new(), []
    for i, p in enumerate(fine):
        if closed:
            t = fine[(i + 1) % (len(fine) - 1)] - fine[(i - 1) % (len(fine) - 1)]
        else:
            t = fine[min(i + 1, len(fine) - 1)] - fine[max(i - 1, 0)]
        s = V((-t.y, t.x, 0)).normalized() * wide / 2
        rows.append((bm.verts.new(p + s), bm.verts.new(p - s)))
    for a, b in zip(rows, rows[1:]):
        bm.faces.new((a[0], a[1], b[1], b[0]))
    return project(bm, view, lift, on=on)


def rounded(points, r, n=4):
    """Outline with its corners rounded."""
    res = []
    for i, p in enumerate(points):
        p, a, b = V(p), V(points[i - 1]), V(points[(i + 1) % len(points)])
        k = min(r, (a - p).length * 0.45, (b - p).length * 0.45)
        s, e = p + (a - p).normalized() * k, p + (b - p).normalized() * k
        res += [tuple(s.lerp(p, t).lerp(p.lerp(e, t), t)) for t in (j / n for j in range(n + 1))]
    return res


def letters(text, size, at, wide=1.0):
    """The outline of a text, as a flat mesh centered on `at`."""
    cu = bpy.data.curves.new("t", "FONT")
    cu.body, cu.size, cu.align_x, cu.align_y, cu.resolution_u, cu.offset = text, size, "CENTER", "CENTER", 3, 0.012 * size
    ob = bpy.data.objects.new("t", cu)
    bpy.context.collection.objects.link(ob)
    bpy.context.view_layer.update()
    m = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bm = bmesh.new()
    bm.from_mesh(m)
    bpy.data.objects.remove(ob)
    bm.transform(Matrix.Translation(V((*at, 0))) @ Matrix.Diagonal((wide, 1, 1, 1)))
    return dice(bm, 0.05, "xy")


# --- Body: wheel arches, and the white doors between two cuts
DOOR0, DOOR1, REAR = 1.12, 0.03, -1.02


def livery(p, n):
    white = REAR + 0.01 < p.z < DOOR0 - 0.001 and p.y > 0.30 and (abs(p.x) > 0.70)
    c = WHITE if white else BLACK
    if p.y < 0.30:
        c = srgb(0x111214)
    return mix(c, srgb(0x7A6A55), max(0.0, 0.62 - p.y) * 0.55 * (0.6 + noise(p, 4)))


ARCH = 0.415
body = boolean(body, join(*[rod((s * 0.52, TIRE + 0.015, z), (s * 1.3, TIRE + 0.015, z), ARCH, 47) for z in AXLES for s in (-1, 1)]))
cut = BVHTree.FromBMesh(body)
for z in AXLES:
    for s in (-1, 1):
        hit = cut.ray_cast(V((s * 3, TIRE + 0.2, z)), V((-s, 0, 0)))[0]
        assert abs(hit.x) < 0.6, f"the arch at {s}, {z} was not cut: {hit}"
for z in (REAR + 0.008, REAR + 0.012, DOOR0 - 0.003, DOOR0 + 0.003):
    bmesh.ops.bisect_plane(body, geom=body.verts[:] + body.edges[:] + body.faces[:], plane_co=(0, 0, z), plane_no=(0, 0, 1))
for y in (0.298, 0.302):
    bmesh.ops.bisect_plane(body, geom=body.verts[:] + body.edges[:] + body.faces[:], plane_co=(0, y, 0), plane_no=(0, 1, 0))
outward(body)
add(body, mat="paint.gloss", smooth=40, paint=livery)
for z in AXLES:
    liner = rod((0.53, TIRE + 0.015, z), (0.93, TIRE + 0.015, z), ARCH + 0.004, 32)
    bmesh.ops.delete(liner, geom=[f for f in liner.faces if f.normal.x > 0.9], context="FACES")
    bmesh.ops.reverse_faces(liner, faces=liner.faces)
    bmesh.ops.bisect_plane(liner, geom=liner.verts[:] + liner.edges[:] + liner.faces[:], plane_co=(0, 0.262, 0), plane_no=(0, -1, 0), clear_outer=True)
    add(liner, srgb(0x0B0C0D), both=True)
    lip = [(z + (ARCH + 0.012) * math.cos(a), TIRE + 0.015 + (ARCH + 0.012) * math.sin(a)) for a in np.linspace(math.radians(-14), math.radians(194), 40)]
    add(line(lip, "side", 0.026, 0.010, on=smooth_body), BLACK, "paint.gloss", both=True)


def cab_paint(p, n):
    return BLACK if p.y < 1.006 and p.z > 0.4 else WHITE


add(cab, WHITE, "paint.gloss", 40, paint=cab_paint)

# --- Glass, each one inside its rubber
fw = rounded([(-0.735, 1.005), (0.735, 1.005), (0.585, 1.385), (-0.585, 1.385)], 0.07)
add(project(fw, "front", 0.004, on=smooth_cab), GLASS, "resin.glass", 60)
add(line(fw, "front", 0.03, 0.005, True, on=smooth_cab), RUBBER)
bw = rounded([(-0.72, 1.065), (0.72, 1.065), (0.57, 1.375), (-0.57, 1.375)], 0.07)
add(project(bw, "back", 0.004, on=smooth_cab), GLASS, "resin.glass", 60)
add(line(bw, "back", 0.028, 0.005, True, on=smooth_cab), RUBBER)
FRONT = rounded([(0.80, 1.035), (0.085, 1.04), (0.085, 1.375), (0.17, 1.375), (0.27, 1.325)], 0.035)
BACK = rounded([(-0.015, 1.04), (-0.945, 1.055), (-0.945, 1.16), (-0.80, 1.375), (-0.015, 1.375)], 0.045)
for w in (FRONT, BACK):
    add(project(w, "side", 0.004, 0.025, on=smooth_cab), GLASS, "resin.glass", 60, both=True)
    add(line(w, "side", 0.020, 0.0055, True, 0.025, on=smooth_cab), RUBBER, both=True)
add(line([(-0.70, 1.05), (-0.70, 1.37)], "side", 0.022, 0.006, on=smooth_cab), RUBBER, both=True)

# --- Doors, hood and trunk
GAP = srgb(0x050506)
arch = [(AXLES[1] + 0.47 * math.cos(a), TIRE + 0.47 * math.sin(a)) for a in np.linspace(math.radians(20), math.radians(66), 10)]
add(line([(DOOR0 - 0.10, 0.31), (DOOR0, 0.36), (DOOR0, 0.90), (DOOR0 - 0.04, 0.965)], "side"), GAP, both=True)
add(line([(DOOR1, 0.31), (DOOR1, 0.97)], "side"), GAP, both=True)
add(line([(0.035, 0.99), (0.035, 1.38)], "side", 0.006, 0.003, on=smooth_cab), GAP, both=True)
add(line([(DOOR0 - 0.10, 0.31), (-0.70, 0.31), *arch, (REAR, 0.84), (REAR, 0.97)], "side"), GAP, both=True)
add(line([(-1.0, 1.02), (-1.0, 1.17), (-0.83, 1.40)], "side", 0.006, 0.003, on=smooth_cab), GAP, both=True)
add(line([(0.68, 1.03), (0.70, 1.7), (0.63, 2.25), (0.52, 2.47)], "top", 0.008), GAP, both=True)
add(line([(0.70, -1.93), (0.70, -2.45), (0.66, -2.62)], "top", 0.008), GAP, both=True)
add(line([(0.42, 1.10), (0.40, 1.7), (0.33, 2.44)], "top", 0.03, 0.007), BLACK, "paint.gloss", both=True)  # folds of the hood
add(slab([(1.16, 0.955), (0.98, 0.985), (0.98, 0.995), (1.16, 0.968)], 0.66, 0.002), srgb(0x0A0A0B))  # cowl
for x, tilt in ((-0.62, 6), (0.02, 4)):
    add(tube([(x, 1.00, 1.05), (x + 0.10, 1.035, 1.035), (x + 0.58, 1.045 + tilt * 0.001, 1.075)], 0.008, 6), RUBBER)
# Rub strips and handles
for a, b in ((DOOR0 - 0.03, DOOR1 + 0.03), (DOOR1 - 0.03, -0.72)):
    add(line([(a, 0.555), (b, 0.555)], "side", 0.050, 0.010), WHITE, both=True)
    add(line([(a, 0.528), (b, 0.528)], "side", 0.004, 0.011), GAP, both=True)
for z in (0.16, -0.88):
    add(project(rounded([(z - 0.085, 0.845), (z + 0.085, 0.845), (z + 0.085, 0.885), (z - 0.085, 0.885)], 0.015), "side", 0.004), GAP, both=True)
    add(box((0.022, 0.022, 0.15), (0.985, 0.868, z), 0.008), RUBBER, both=True)
add(rod((0.97, 0.80, -1.60), (0.982, 0.80, -1.60), 0.075, 24), BLACK, "paint.gloss")  # fuel door

# --- Letters
INK, GOLD = srgb(0x0B1430), srgb(0xC9A23A)


def side_text(text, size, z, y, color, wide=1.0):
    for s in (1, -1):
        bm = letters(text, size, (0, 0), wide)
        bm.transform(Matrix.Diagonal((-1, 1, 1, 1)) if s > 0 else Matrix.Identity(4))
        bm.transform(Matrix.Translation(V((z, y, 0))))
        p = Piece(project(bm, "side", 0.004), color=color, node="LabCar")
        pieces.append(p if s > 0 else p.mirror())


side_text("POLICE", 0.265, 0.585, 0.725, INK, 1.12)
side_text("TO PROTECT AND TO SERVE", 0.058, -0.47, 0.74, INK, 1.05)
side_text("EMERGENCY 911", 0.075, -2.02, 0.80, WHITE, 1.0)
side_text("27", 0.15, 1.36, 0.80, WHITE, 1.0)
add(line([(DOOR0 - 0.02, 0.615), (REAR + 0.03, 0.615)], "side", 0.014, 0.004), GOLD, both=True)
star = [((0.105 if k % 2 == 0 else 0.052) * math.sin(k * math.pi / 7) - 0.47, (0.105 if k % 2 == 0 else 0.052) * math.cos(k * math.pi / 7) + 0.855) for k in range(14)]
add(project([(a, b - 0.005) for a, b in star], "side", 0.004), GOLD, "gunmetal.chrome", both=True)
bm = letters("POLICE", 0.115, (0, 0), 1.2)
bm.transform(Matrix.Diagonal((-1, 1, 1, 1)))
bm.transform(Matrix.Translation(V((0, 0.835, 0))))
add(project(bm, "back", 0.004), WHITE)
bm = letters("27", 0.55, (0, 0), 1.1)
bm.transform(rot("z", 180))
bm.transform(Matrix.Diagonal((-1, 1, 1, 1)))
bm.transform(Matrix.Translation(V((0, -0.78, 0))))
add(project(bm, "top", 0.004), INK)

# --- Face: grille, lamps, bumper and push bar
grille = rounded([(-0.37, 0.51), (0.37, 0.51), (0.41, 0.70), (-0.41, 0.70)], 0.05)
add(project(grille, "front", 0.004), srgb(0x050505))
add(line(grille, "front", 0.026, 0.014, True), CHROME, "gunmetal.chrome")
for k in range(5):
    y = 0.54 + k * 0.032
    add(line([(-0.37 - k * 0.004, y), (0.37 + k * 0.004, y)], "front", 0.008, 0.012), CHROME, "gunmetal.chrome")
for k in range(-4, 5):
    add(line([(k * 0.085, 0.515), (k * 0.088, 0.695)], "front", 0.006, 0.010), srgb(0x55595E), "gunmetal.chrome")
lamp = rounded([(0.45, 0.535), (0.80, 0.545), (0.80, 0.695), (0.47, 0.70)], 0.02)
wrap = rounded([(2.20, 0.56), (2.52, 0.545), (2.50, 0.695), (2.24, 0.70)], 0.02)
add(project(lamp, "front", 0.005), srgb(0xA9B2BA), "gunmetal.chrome", both=True)
add(line(lamp, "front", 0.012, 0.008, True), GAP, both=True)
for x in (0.545, 0.69):
    at = smooth_body.ray_cast(V((x, 0.62, 4)), V((0, 0, -1)))
    add(lathe([(0, 0.058), (0.004, 0.054), (0.008, 0.030), (0.010, 0.0)], at[0], at[0] + at[1], 20, False), srgb(0xFFF6DC), "resin.glow", both=True, ao=0)
add(project(wrap, "side", 0.005), srgb(0xB04E0A), "resin.glass", both=True)
add(line(wrap, "side", 0.010, 0.007, True), GAP, both=True)
for view, sign in (("front", 1), ("back", -1)):
    y = 0.455 if sign > 0 else 0.60
    add(line([(-0.80, y), (0.80, y)], view, 0.020, 0.012), srgb(0x9EA4AA), "gunmetal.chrome")
    zs = (2.20, 2.48) if sign > 0 else (-2.56, -1.70)
    add(line([(zs[0], y), (zs[1], y)], "side", 0.020, 0.012), srgb(0x9EA4AA), "gunmetal.chrome", both=True)
add(project(rounded([(-0.55, 0.29), (0.55, 0.29), (0.55, 0.37), (-0.55, 0.37)], 0.02), "front", 0.004), srgb(0x050505))
Z = 2.83
for x in (-0.30, 0.30):
    add(tube([(x, 0.30, 2.55), (x, 0.31, Z - 0.02), (x, 0.36, Z + 0.02), (x, 0.72, Z + 0.02), (x, 0.80, Z - 0.03)], 0.026, 10), srgb(0x101113))
    add(box((0.05, 0.42, 0.018), (x, 0.55, Z + 0.05), 0.006), RUBBER)
for y in (0.42, 0.58, 0.73):
    add(rod((-0.31, y, Z + 0.015), (0.31, y, Z + 0.015), 0.021, 12), srgb(0x101113))
add(tube([(-0.30, 0.46, Z), (-0.62, 0.47, Z - 0.03), (-0.76, 0.50, Z - 0.12), (-0.78, 0.60, Z - 0.14), (-0.62, 0.68, Z - 0.03), (-0.30, 0.69, Z)], 0.018, 10), srgb(0x101113), both=True)


def plate(z, y, turn):
    m = Matrix.Translation(V((0, y, z))) @ rot("y", turn)
    add(box((0.31, 0.155, 0.012), round_=0.004), srgb(0xD9DCDD))
    pieces[-1].bm.transform(m)
    for text, size, dy, c in (("27 WRL 5", 0.082, -0.008, srgb(0x14306E)), ("EXEMPT", 0.026, 0.056, srgb(0x8A1512))):
        bm = letters(text, size, (0, dy))
        bm.transform(m @ Matrix.Translation(V((0, 0, 0.008))))
        add(bm, c)


# --- Tail
tail = rounded([(0.50, 0.70), (0.80, 0.69), (0.80, 0.90), (0.50, 0.915)], 0.03)
tail_side = rounded([(-2.64, 0.70), (-2.38, 0.71), (-2.47, 0.90), (-2.62, 0.91)], 0.03)
add(project(tail, "back", 0.006), srgb(0x8E0B0E), "resin.glass", both=True)
add(project(tail_side, "side", 0.006), srgb(0x8E0B0E), "resin.glass", both=True)
add(project(rounded([(0.52, 0.715), (0.62, 0.715), (0.62, 0.775), (0.52, 0.775)], 0.01), "back", 0.009), srgb(0xC9CED2), "resin.glass", both=True)
add(project(rounded([(0.55, 0.80), (0.78, 0.79), (0.78, 0.87), (0.55, 0.88)], 0.02), "back", 0.009), srgb(0xE01512), "resin.glow", both=True, ao=0)
for t, v in ((tail, "back"), (tail_side, "side")):
    add(line(t, v, 0.010, 0.008, True), GAP, both=True)
plate(TAIL - 0.030, 0.705, 180)
add(rod((0.52, 0.27, -2.45), (0.52, 0.255, -2.74), 0.032, 14), srgb(0x6A6D70), "gunmetal")
add(box((1.5, 0.06, 3.2), (0, 0.23, 0.1), 0.02), srgb(0x0B0C0D))

# --- Mirrors, spotlights and antennas
mirror = box((0.20, 0.135, 0.10), round_=0.04, segments=3)
mirror.transform(Matrix.Translation(V((0.985, 1.065, 0.80))) @ rot("y", -8))
add(mirror, BLACK, "paint.gloss", both=True)
add(box((0.165, 0.100, 0.004), (0.985, 1.065, 0.748), 0.0), CHROME, "gunmetal.chrome", both=True)
add(tube([(0.80, 1.02, 0.78), (0.86, 1.03, 0.79), (0.92, 1.05, 0.80)], 0.028, 8), BLACK, both=True)
add(tube([(0.79, 1.07, 0.80), (0.85, 1.13, 0.90), (0.88, 1.18, 0.94)], 0.012, 8), CHROME, "gunmetal.chrome", both=True)
add(lathe([(0, 0.02), (0.02, 0.055), (0.07, 0.082), (0.10, 0.085), (0.105, 0.078)], (0.88, 1.20, 0.90), (0.89, 1.205, 1.0), 20), srgb(0x15171A), "paint.gloss", both=True)
add(rod((0.8905, 1.2052, 1.004), (0.8907, 1.2053, 1.007), 0.074, 20), srgb(0xD7DDE2), "gunmetal.chrome", both=True)
add(rod((0.35, 1.02, -2.15), (0.35, 1.62, -2.30), 0.004, 6, 0.002), RUBBER)
add(rod((-0.2, 1.46, -0.85), (-0.2, 1.50, -0.85), 0.022, 12, 0.012), RUBBER)

# --- Light bar: the lenses are other meshes, so that they can flash
BAR = 1.555
for x in (-0.42, 0.42):
    add(box((0.05, 0.10, 0.16), (x, 1.485, -0.12), 0.012), srgb(0x1A1B1D))
add(box((1.24, 0.035, 0.29), (0, BAR - 0.035, -0.12), 0.012), srgb(0x141517))
add(box((1.22, 0.018, 0.27), (0, BAR + 0.065, -0.12), 0.008), srgb(0x141517))
add(box((0.16, 0.082, 0.26), (0, BAR + 0.018, -0.12), 0.01), srgb(0x55595E), "gunmetal.chrome")
for node, s, c in (("LabCarRed", -1, srgb(0xFF1B14)), ("LabCarBlue", 1, srgb(0x1E4BFF))):
    for k in range(4):
        add(box((0.122, 0.078, 0.272), (s * (0.147 + k * 0.128), BAR + 0.018, -0.12), 0.012), c, "resin.glow", node=node, ao=0.35)

# --- A wheel, centered, looking to +X
W = "LabWheel"
tire = [(-0.112, 0.225), (-0.118, 0.255), (-0.120, 0.295), (-0.108, 0.330), (-0.088, 0.342), (-0.030, TIRE), (0.030, TIRE), (0.088, 0.342), (0.108, 0.330), (0.120, 0.295), (0.118, 0.255), (0.112, 0.225)]
add(lathe([(d + 0.12, r) for d, r in tire], (-0.12, 0, 0), (0.12, 0, 0), 48, False), RUBBER, "plain.rubber", 30, node=W)
for d in (-0.062, -0.022, 0.022, 0.062):
    add(lathe([(0, TIRE - 0.002), (0.0005, TIRE + 0.0012), (0.008, TIRE + 0.0012), (0.0085, TIRE - 0.002)], (d - 0.004, 0, 0), (d + 0.005, 0, 0), 48, False), srgb(0x050505), node=W)
for k in range(48):
    a = math.tau * k / 48
    for s in (-1, 1):
        b = box((0.030, 0.006, 0.010), (s * 0.098, 0.3375, 0))
        b.transform(rot("z", 0) @ rot("x", math.degrees(a)))
        add(b, srgb(0x0A0A0A), node=W)
rim = [(0.0, 0.225), (0.0, 0.232), (0.012, 0.232), (0.016, 0.218), (0.045, 0.205), (0.075, 0.198), (0.085, 0.182), (0.070, 0.165), (0.052, 0.110), (0.046, 0.085), (0.046, 0.0)]
face = lathe([(-d + 0.112, r) for d, r in rim][::-1], (0, 0, 0), (0.12, 0, 0), 40, False)
if sum(f.normal.x * f.calc_area() for f in face.faces) < 0:
    bmesh.ops.reverse_faces(face, faces=face.faces)
add(face, srgb(0x17191B), "paint.gloss", 40, node=W)
for k in range(12):
    a = math.tau * (k + 0.5) / 12
    c = V((0.0405, 0.147 * math.cos(a), 0.147 * math.sin(a)))
    add(rod(c, c + V((0.004, 0, 0)), 0.0165, 12), srgb(0x020202), node=W)
add(lathe([(0, 0.082), (0.012, 0.080), (0.030, 0.062), (0.045, 0.040), (0.050, 0.0)], (0.066, 0, 0), (0.116, 0, 0), 28, False), CHROME, "gunmetal.chrome", 50, node=W)
for k in range(5):
    a = math.tau * k / 5
    add(rod((0.066, 0.058 * math.cos(a), 0.058 * math.sin(a)), (0.094, 0.058 * math.cos(a), 0.058 * math.sin(a)), 0.011, 8), srgb(0x8E949A), "gunmetal.chrome", node=W)
add(rod((-0.09, 0, 0), (-0.06, 0, 0), 0.21, 24), srgb(0x1C1D1F), node=W)

write(out / "police_car.glb", pieces, reach=0.35, dark=0.30)
