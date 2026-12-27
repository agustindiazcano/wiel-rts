"""American ambulance: the cab of a van with a box behind (type III), 6.9 m long, 2.4 m wide and 2.8 m
high. Its cab doors, its side door and its two back doors open, and the box has its stretcher, bench and
cabinets. From photographs of the inside of ambulances; see README."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from kit import *

out = start()
PAINT, ORANGE, BLUE, RED = srgb(0xEDEFF0), srgb(0xE8560C), srgb(0x1446A0), srgb(0xD01414)
GRAY, DARK, ALU = srgb(0x8B8F92), srgb(0x101113), srgb(0xB9BEC2)
AXLE, R = (2.42, -1.95), 0.395

belt = curve((0.3, 0.965), (0.9, 1.0), (1.28, 0.985), (1.60, 0.93), (2.10, 0.83))


def van(x, y, z):
    """Narrower up and at the nose."""
    k = belt(y) * (1 - 0.13 * max(0, (z - 2.3) / 0.95) ** 2.2)
    if y < 1.35:  # the nose is round from above
        z -= 0.14 * max(0, (z - 2.6) / 0.7) * abs(x) ** 2.5
    elif z > 1.5:
        z -= 0.10 * abs(x) ** 2.2
    return x * k, y, z


def grid(bm, step=0.13):
    return dice(bm, step)


cab = bent(grid(bevel(slab([(3.27, 0.46), (3.30, 0.80), (3.24, 1.04), (3.08, 1.10), (2.52, 1.235), (1.98, 1.955), (1.80, 2.045), (1.12, 2.10), (1.12, 0.46)], 0.99), 0.05, 3)), van)
tree = BVHTree.FromBMesh(cab)
BOX = (1.20, 0.56, 2.78, -3.50, 1.16)  # half width, bottom, top, back, front
W, B, T, Z0, Z1 = BOX
module = bevel(box((2 * W, T - B, Z1 - Z0), (0, (T + B) / 2, (Z0 + Z1) / 2)), 0.035, 3)
mtree = BVHTree.FromBMesh(module)
kit = Kit("Ambulance", (tree, mtree))


def arch(zc, r=0.47):
    return join(*[rod((s * 0.66, R + 0.02, zc), (s * 1.6, R + 0.02, zc), r, 40) for s in (-1, 1)])


cab = boolean(cab, arch(AXLE[0]))
room = bent(grid(slab([(2.36, 0.66), (2.36, 1.17), (1.93, 1.88), (1.78, 1.965), (1.10, 2.02), (1.10, 0.66)], 0.90), 0.2), van)
room = boolean(room, arch(AXLE[0], 0.50))
cab = boolean(cab, room)
FLOOR = 0.86
module = boolean(module, arch(AXLE[1]))
module = boolean(module, box((2 * W - 0.12, T - 0.07 - FLOOR, Z1 - Z0 - 0.12), (0, (T - 0.07 + FLOOR) / 2, (Z0 + Z1) / 2)))
module = boolean(module, box((0.62, 1.10, 0.4), (0, FLOOR + 0.55, Z1)))  # the way to the cab


def outer(p, n):
    c = PAINT
    lo, hi = (1.12, 1.36) if p.z < Z1 else (0.98, 1.16)
    if abs(n.y) < 0.6 and lo < p.y < hi:
        c = ORANGE
    if p.z > 3.0 and p.y < 0.60:
        c = DARK
    return mix(c, srgb(0x6A5F50), max(0.0, 0.75 - p.y) * 0.8 * (0.6 + noise(p, 3)))


def cab_inner(p, n):
    return srgb(0x8C8880) if p.y > 1.85 else (srgb(0x4A4C50) if p.y > 0.72 else DARK)


def box_inner(p, n):
    if p.y < FLOOR + 0.01:
        return srgb(0x5F6E78)
    return srgb(0xD4D7D6)


paint, clean = kit.skin(outer, cab_inner), kit.skin(outer, box_inner)
for bm, levels in ((cab, (0.98, 1.16)), (module, (1.12, 1.36, 0.75))):  # the stripe has clean edges
    for y in levels:
        for d in (-0.002, 0.002):
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, y + d, 0), plane_no=(0, 1, 0))
for z in np.arange(Z0 + 0.4, Z1, 0.4):
    bmesh.ops.bisect_plane(module, geom=module.verts[:] + module.edges[:] + module.faces[:], plane_co=(0, 0, float(z)), plane_no=(0, 0, 1))

# --- Cab: doors, windshield
kit.doors("Cab", (0.975, 1.0, 2.36), 62)
a = [(AXLE[0] + 0.52 * math.cos(t), R + 0.02 + 0.52 * math.sin(t)) for t in np.linspace(math.radians(158), math.radians(112), 6)]
edge = [(1.34, 0.68), (AXLE[0] - 0.52, 0.68), *a, (2.30, 0.93), (2.30, 1.27), (1.86, 1.93), (1.34, 1.985)]
glass = rounded([(1.42, 1.28), (2.18, 1.28), (1.80, 1.84), (1.42, 1.885)], 0.05)
cab = kit.leaf(cab, "Cab", edge, glass, "side", (0.45, 1.3), paint, tree, both=True)
shield = rounded([(-0.80, 1.285), (0.80, 1.285), (0.70, 1.885), (-0.70, 1.885)], 0.09)
cab = boolean(cab, prism(shield, "front", 1.72, 3.4))
kit.window("Windshield", shield, "front", tree, lift=-0.012, frame=0.035)
kit.add(cab, mat="paint.gloss", smooth=40, paint=paint)

# --- Box: a door on the right side, two behind, and windows
kit.door("Side", (-1.19, 1.5, 0.92), 95)
side = [(0.16, FLOOR + 0.005), (0.92, FLOOR + 0.005), (0.92, 2.52), (0.16, 2.52)]
hole = rounded([(0.30, 1.72), (0.78, 1.72), (0.78, 2.30), (0.30, 2.30)], 0.06)
module = kit.leaf(module, "Side", side, hole, "side", (-1.35, -1.05), clean, mtree)
kit.doors("Back", (1.02, 1.5, -3.49), 0)
kit.lines = [l for l in kit.lines if not l.startswith("part Back")]
kit.door("BackL", (1.02, 1.5, -3.49), 105)
kit.door("BackR", (-1.02, 1.5, -3.49), -105)
back = [(0.0, FLOOR + 0.005), (1.02, FLOOR + 0.005), (1.02, 2.48), (0.0, 2.48)]
hole = rounded([(0.20, 1.62), (0.82, 1.62), (0.82, 2.25), (0.20, 2.25)], 0.06)
module = kit.leaf(module, "Back", back, hole, "front", (-3.7, -3.38), clean, mtree, both=True)
hole = rounded([(-1.35, 1.75), (-0.45, 1.75), (-0.45, 2.25), (-1.35, 2.25)], 0.06)
module = boolean(module, prism(hole, "side", -1.4, -1.0))
kit.window("BenchGlass", hole, "side", mtree, right=True)
kit.add(module, mat="paint.gloss", smooth=40, paint=clean, ao=0.5)

# --- Outside details
for z in AXLE:
    liner = rod((0.67, R + 0.02, z), (1.18 if z < 0 else 0.93, R + 0.02, z), 0.474, 32)
    bmesh.ops.delete(liner, geom=[f for f in liner.faces if f.normal.x > 0.9], context="FACES")
    bmesh.ops.reverse_faces(liner, faces=liner.faces)
    bmesh.ops.bisect_plane(liner, geom=liner.verts[:] + liner.edges[:] + liner.faces[:], plane_co=(0, 0.47, 0), plane_no=(0, -1, 0), clear_outer=True)
    kit.add(liner, DARK, both=True)
lip = [(AXLE[1] + 0.485 * math.cos(t), R + 0.02 + 0.485 * math.sin(t)) for t in np.linspace(math.radians(18), math.radians(162), 30)]
kit.add(line(lip, "side", 0.05, 0.016, on=mtree), ALU, "gunmetal.chrome", both=True)
kit.add(box((1.7, 0.24, 5.9), (0, 0.50, -0.2)), DARK)
grille = rounded([(-0.50, 0.70), (0.50, 0.70), (0.53, 0.97), (-0.53, 0.97)], 0.03)
kit.add(project(grille, "front", 0.006, on=tree), srgb(0x050505))
kit.add(line(grille, "front", 0.03, 0.018, True, on=tree), CHROME, "gunmetal.chrome")
for k in range(4):
    kit.add(line([(-0.50, 0.745 + k * 0.062), (0.50, 0.745 + k * 0.062)], "front", 0.024, 0.016, on=tree), CHROME, "gunmetal.chrome")
lamp = rounded([(0.56, 0.72), (0.80, 0.72), (0.80, 0.955), (0.56, 0.955)], 0.02)
kit.add(project(lamp, "front", 0.008, on=tree), srgb(0xC9D2D8), "gunmetal.chrome", both=True)
kit.add(line(lamp, "front", 0.016, 0.012, True, on=tree), DARK, both=True)
at = tree.ray_cast(V((0.68, 0.84, 5)), V((0, 0, -1)))
kit.add(lathe([(0, 0.085), (0.006, 0.080), (0.012, 0.045), (0.014, 0)], at[0], at[0] + at[1], 24, False), srgb(0xFFF4DA), "resin.glow", ao=0, both=True)
kit.add(bevel(box((1.86, 0.20, 0.12), (0, 0.555, 3.23)), 0.03, 3), CHROME, "gunmetal.chrome")
kit.add(box((1.90, 0.07, 0.34), (0, 0.50, -3.62), 0.01), srgb(0x77797B), "gunmetal")  # step behind
for x in np.linspace(-0.85, 0.85, 18):
    kit.add(box((0.018, 0.008, 0.30), (float(x), 0.538, -3.62)), srgb(0x3A3B3D), "gunmetal")
for z in (1.45,):
    kit.add(box((0.022, 0.03, 0.15), (0.985, 1.215, z), 0.008), DARK, part="Cab", both=True)
arm = tube([(0.93, 1.32, 2.14), (1.08, 1.34, 2.20), (1.20, 1.36, 2.20)], 0.013, 6)
kit.add(arm, DARK, part="Cab", both=True)
kit.add(bevel(box((0.20, 0.36, 0.07), (1.22, 1.48, 2.20)), 0.025, 3), DARK, part="Cab", both=True)
kit.add(box((0.165, 0.31, 0.004), (1.22, 1.48, 2.163)), CHROME, "gunmetal.chrome", part="Cab", both=True)
for x in (-0.62, 0.05):
    kit.add(tube([(x, 1.26, 2.52), (x + 0.12, 1.30, 2.50), (x + 0.55, 1.315, 2.47)], 0.010, 6), RUBBER)
# Handles of the box
for part, x, z in (("Side", -1.215, 0.24),):
    kit.add(box((0.02, 0.22, 0.09), (x, 1.46, z), 0.008), CHROME, "gunmetal.chrome", part=part)
kit.add(box((0.09, 0.22, 0.02), (0.07, 1.46, -3.515), 0.008), CHROME, "gunmetal.chrome", part="Back", both=True)
kit.add(tube([(0.12, 1.95, -3.50), (0.12, 1.95, -3.56), (0.12, 2.35, -3.56), (0.12, 2.35, -3.50)], 0.012, 6), ALU, "gunmetal", part="Back", both=True)
# Lockers on the left side
for z0, z1, y0, y1 in ((0.16, 1.05, 0.66, 2.45), (-0.62, 0.08, 0.66, 1.08), (-3.38, -2.55, 0.66, 1.75)):
    kit.add(line(rounded([(z0, y0), (z1, y0), (z1, y1), (z0, y1)], 0.03), "side", 0.010, 0.004, True, 0.2, on=mtree), GAP)
    kit.add(box((0.02, 0.10, 0.12), (1.208, (y0 + y1) / 2, z0 + 0.12), 0.01), CHROME, "gunmetal.chrome")


def star(r=1.0):
    """The six bars of the medical services, with the staff and the snake."""
    bars = [box((0.30 * r, 1.0 * r, 0.004)) for _ in range(3)]
    for k, b in enumerate(bars):
        b.transform(rot("z", 60 * k))
    snake = tube([(0.10 * r * math.sin(t * 9) * (1 - 0.35 * t), (-0.30 + 0.62 * t) * r, 0.006 + 0.004 * math.cos(t * 9)) for t in np.linspace(0, 1, 30)], 0.018 * r, 5)
    return join(*bars), join(box((0.035 * r, 0.80 * r, 0.004), (0, 0, 0.004)), snake)


def badge(at, turn, r, part="-"):
    m = Matrix.Translation(V(at)) @ rot("y", turn)
    for bm, c in zip(star(r), (BLUE, PAINT)):
        bm.transform(m)
        kit.add(bm, c, part=part)


for s in (1, -1):
    badge((s * 1.204, 2.05, -2.35 if s < 0 else -1.1), 90 * s, 0.62)
badge((0.52, 1.24, -3.506), 180, 0.30, "BackL")
badge((-0.52, 1.24, -3.506), 180, 0.30, "BackR")


def sign(text, size, at, turn, color, part="-", wide=1.1, flip=False):
    bm = letters(text, size, (0, 0), wide)
    if flip:
        bm.transform(Matrix.Diagonal((-1, 1, 1, 1)))
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    bm.transform(Matrix.Translation(V(at)) @ rot("y", turn))
    kit.add(bm, color, part=part)


for s in (1, -1):
    sign("AMBULANCE", 0.27, (s * 1.204, 1.24, -1.75), 90 * s, PAINT)
sign("AMBULANCE", 0.24, (0, 2.60, -3.505), 180, RED)
sign("EMERGENCY MEDICAL SERVICES", 0.105, (1.204, 1.52, -1.2), 90, BLUE)
sign("EMERGENCY MEDICAL SERVICES", 0.105, (-1.204, 1.52, -1.2), -90, BLUE)
sign("AMBULANCE", 0.25, (0, 2.36, 1.166), 0, RED, flip=True)  # to be read in a mirror
for s in (1, -1):
    sign("53", 0.30, (s * 1.204, 2.30, 0.60 if s > 0 else -0.10), 90 * s, RED)

# --- Lights
A, C, white = [], [], []
for s, res in ((-1, A), (1, C)):
    res += [box((0.24, 0.15, 0.05), (s * 0.98, 2.62, 1.185), 0.015), box((0.24, 0.15, 0.05), (s * 0.60, 2.62, 1.185), 0.015)]
    res += [box((0.05, 0.15, 0.24), (s * 1.22, 2.63, z), 0.015) for z in (0.95, -3.28)]
    res += [box((0.22, 0.15, 0.05), (s * 1.02, 2.63, -3.52), 0.015)]
    white.append(box((0.05, 0.13, 0.26), (s * 1.22, 2.63, -1.2), 0.015))
white.append(box((0.26, 0.13, 0.05), (0, 2.62, 1.185), 0.015))
kit.flash("LightsA", srgb(0xFF1B14), (-0.8, 2.75, 1.4), A)
kit.flash("LightsB", srgb(0xFF1B14), (0.8, 2.75, 1.4), C)
for bm in white:
    kit.add(bm, srgb(0xFFF7E6), "resin.glow", ao=0)
for y, c, m in ((0.80, 0xB01010, "resin.glass"), (0.98, 0xD9720A, "resin.glass"), (0.67, 0xD8DCDD, "resin.glass")):
    kit.add(box((0.14, 0.13, 0.04), (1.11, y, -3.51), 0.012), srgb(c), m, both=True)

# --- Inside of the cab
for s in (1, -1):
    seat(kit, (s * 0.46, 0.67, 1.62), 0.52, srgb(0x3A3D42), 0.66)
kit.add(bevel(prism([(2.36, 0.72), (2.36, 1.17), (2.22, 1.20), (2.06, 1.15), (2.04, 0.95), (2.18, 0.76)], "side", -0.86, 0.86), 0.02), srgb(0x2B2D31))
kit.add(bevel(box((0.36, 0.42, 0.55), (0, 0.86, 2.05)), 0.04, 3), srgb(0x232428))  # engine cover
gauges(kit, (0.46, 1.10, 2.035))
steering(kit, (0.46, 1.07, 1.90), -50, 0.20)
kit.add(box((0.26, 0.15, 0.03), (0, 1.10, 2.035), 0.01), srgb(0x050506))
for k, c in enumerate((0xE01512, 0xE8A010, 0x38D060, 0xE01512)):
    kit.add(box((0.04, 0.03, 0.012), (-0.09 + k * 0.06, 1.12, 2.014), 0.003), srgb(c), "resin.glow", ao=0)
kit.add(box((1.70, 0.02, 1.2), (0, 0.672, 1.75)), DARK)

# --- Inside of the box: stretcher, bench, cabinets, chair
F = FLOOR + 0.012
STEEL, WHITE_, PAD = srgb(0xB4B9BC), srgb(0xE6E8E6), srgb(0x1F4E79)
kit.add(box((2.24, 0.012, 4.50), (0, FLOOR + 0.004, -1.17)), srgb(0x66747D), "plain.gloss")
sx, sz = 0.02, -1.95
for x in (-0.25, 0.25):  # stretcher
    kit.add(tube([(sx + x, F + 0.44, sz - 0.95), (sx + x, F + 0.44, sz + 0.95)], 0.018, 8), srgb(0xE8B010), "gunmetal")
    for z in (-0.62, 0.62):
        kit.add(tube([(sx + x, F + 0.44, sz + z), (sx + x, F + 0.10, sz + z * 0.55)], 0.014, 6), STEEL, "gunmetal")
        kit.add(rod((sx + x - 0.02, F + 0.065, sz + z * 0.55), (sx + x + 0.02, F + 0.065, sz + z * 0.55), 0.065, 16), DARK, "plain.rubber")
    kit.add(tube([(sx + x * 1.12, F + 0.55, sz - 0.35), (sx + x * 1.16, F + 0.74, sz - 0.30), (sx + x * 1.16, F + 0.74, sz + 0.20), (sx + x * 1.12, F + 0.55, sz + 0.25)], 0.012, 6), STEEL, "gunmetal")
kit.add(tube([(sx - 0.25, F + 0.44, sz - 0.95), (sx - 0.18, F + 0.44, sz - 1.02), (sx + 0.18, F + 0.44, sz - 1.02), (sx + 0.25, F + 0.44, sz - 0.95)], 0.018, 8), srgb(0xE8B010), "gunmetal")
kit.add(box((0.54, 0.10, 1.28), (sx, F + 0.51, sz - 0.30), 0.04, 3), PAD, "resin")
head = box((0.54, 0.10, 0.68), (0, 0.0, 0.34), 0.04, 3)
head.transform(Matrix.Translation(V((sx, F + 0.51, sz + 0.32))) @ rot("x", -32))
kit.add(head, PAD, "resin")
pillow = box((0.40, 0.10, 0.28), (0, 0.09, 0.50), 0.045, 3)
pillow.transform(Matrix.Translation(V((sx, F + 0.51, sz + 0.32))) @ rot("x", -32))
kit.add(pillow, WHITE_, "cloth")
kit.add(box((0.57, 0.035, 0.62), (sx, F + 0.565, sz - 0.55), 0.015), srgb(0xC9CDD0), "cloth")
for z in (-0.75, 0.05):
    kit.add(box((0.58, 0.012, 0.05), (sx, F + 0.588, sz + z)), srgb(0xE8701A), "cloth")
# Bench at the right, with its back
kit.add(box((0.52, 0.40, 2.35), (-0.84, F + 0.20, -2.15), 0.01), srgb(0xD8DBDA))
kit.add(box((0.54, 0.09, 2.35), (-0.84, F + 0.445, -2.15), 0.035, 3), PAD, "resin")
kit.add(box((0.07, 0.34, 2.35), (-1.08, F + 0.80, -2.15), 0.03, 3), PAD, "resin")
for z in (-3.0, -2.2, -1.4):
    kit.add(box((0.55, 0.010, 0.05), (-0.84, F + 0.494, z)), srgb(0xE8701A), "cloth")
# Cabinets at the left
kit.add(box((0.46, 0.86, 3.50), (0.87, F + 0.43, -1.62), 0.01), WHITE_)
kit.add(box((0.50, 0.03, 3.54), (0.86, F + 0.875, -1.62), 0.008), srgb(0x3C566B), "plain.gloss")
for k in range(5):
    z = -3.02 + k * 0.70
    kit.add(box((0.012, 0.72, 0.64), (0.636, F + 0.44, z), 0.004), srgb(0xDDE0DF))
    kit.add(box((0.02, 0.10, 0.02), (0.626, F + 0.62, z + 0.26), 0.005), STEEL, "gunmetal")
kit.add(box((0.36, 0.03, 3.50), (0.92, F + 1.78, -1.62)), WHITE_)
kit.add(box((0.36, 0.03, 3.50), (0.92, F + 1.33, -1.62)), WHITE_)
for k in range(6):
    kit.add(box((0.36, 0.45, 0.03), (0.92, F + 1.555, -3.36 + k * 0.695)), WHITE_)
rand = np.random.default_rng(5)
for k in range(5):  # what the cabinets hold
    z = -3.30 + k * 0.695
    while z < -3.30 + k * 0.695 + 0.52:
        w = float(rand.uniform(0.06, 0.16))
        h = float(rand.uniform(0.10, 0.30))
        c = [0x2A6FB0, 0xE8E8E4, 0xC23A28, 0x3F8E5A, 0xE0A020, 0xB8C4CA][int(rand.integers(6))]
        kit.add(box((0.20, h, w), (0.95, F + 1.345 + h / 2, z + w / 2), 0.006), srgb(c), "plain")
        z += w + 0.02
for k in range(5):
    pane = bmesh.new()
    z = -3.345 + k * 0.695
    pane.faces.new([pane.verts.new(p) for p in ((0.735, F + 1.36, z), (0.735, F + 1.36, z + 0.665), (0.735, F + 1.75, z + 0.665), (0.735, F + 1.75, z))])
    pane.normal_update()
    if pane.faces[:][0].normal.x > 0:
        bmesh.ops.reverse_faces(pane, faces=pane.faces)
        pane.normal_update()
    kit.pane(f"Cabinet{k}", pane, tint=srgb(0xD0DCDC))
# Monitor, oxygen and rails
kit.add(box((0.20, 0.24, 0.32), (0.86, F + 1.02, -1.25), 0.02), srgb(0xC8B018))
kit.add(box((0.006, 0.16, 0.22), (0.757, F + 1.05, -1.25)), srgb(0x04140C), "resin.glass")
kit.add(tube([(0.752, F + 1.05, -1.35), (0.752, F + 1.05, -1.29), (0.752, F + 1.11, -1.27), (0.752, F + 1.00, -1.255), (0.752, F + 1.05, -1.24), (0.752, F + 1.05, -1.15)], 0.0028, 4), srgb(0x40FF80), "resin.glow", ao=0)
kit.add(lathe([(0, 0.0), (0.0, 0.075), (0.55, 0.075), (0.64, 0.03), (0.70, 0.03)], (0.80, F + 0.88, -0.02), (0.80, F + 1.6, -0.02), 18), srgb(0x2E8B4A), "paint.gloss")
for x in (-0.35, 0.35):
    kit.add(tube([(x, 2.70, 0.4), (x, 2.60, 0.35), (x, 2.60, -3.0), (x, 2.70, -3.05)], 0.014, 8), STEEL, "gunmetal")
for z in (-2.6, -1.3, 0.0):
    kit.add(box((0.30, 0.03, 0.75), (0, 2.70, z), 0.01), srgb(0xFFFFFF), "resin.glow", ao=0)
seat(kit, (0.0, F, 0.45), 0.48, PAD, 0.62, -8, mat="resin", yaw=180)
kit.lamp((1.0, 0.98, 0.94), (0, 2.45, -1.3), 5.5)

big_wheel(kit, "Wheel", R, 0.235, srgb(0xC6CBCF))
big_wheel(kit, "Twin", R, 0.225, srgb(0xC6CBCF), True)
kit.wheels("Wheel", [(s * 0.84, R, AXLE[0]) for s in (1, -1)])
kit.wheels("Twin", [(s * 1.04, R, AXLE[1]) for s in (1, -1)])
kit.solid((-0.95, 0.3, 2.36), (0.95, 1.20, 3.36))
kit.solid((-0.97, 0.3, 1.16), (0.97, 0.67, 2.36))
kit.solid((-0.80, 2.02, 1.16), (0.80, 2.10, 1.9))
kit.solid((0.62, 0.3, Z0), (W, T, Z1))  # cabinets and left wall
kit.solid((-W, 0.3, Z0), (W, FLOOR, Z1))
kit.solid((-W, 2.70, Z0), (W, T, Z1))
kit.solid((-W, FLOOR, Z0), (-0.60, 1.35, -0.97))
kit.solid((-W, FLOOR, -0.97), (-1.12, 1.73, 0.16))
kit.solid((-W, 2.27, Z0), (-1.12, T, 0.92))
kit.solid((-W, FLOOR, 0.92), (-0.31, T, Z1))
kit.solid((0.31, FLOOR, Z1 - 0.1), (0.62, T, Z1))
kit.solid((-1.22, FLOOR, 0.16), (-1.12, 2.52, 0.92), "Side")
for s, a0, a1 in (("L", 0.88, 1.0), ("R", -1.0, -0.88)):
    kit.solid((a0, 0.68, 1.34), (a1, 1.26, 2.30), "Cab" + s)
kit.solid((0.0, FLOOR, -3.52), (1.02, 2.48, -3.42), "BackL")
kit.solid((-1.02, FLOOR, -3.52), (0.0, 2.48, -3.42), "BackR")
kit.floor(-0.95, -3.80, 0.95, Z0, 0.44)
kit.floor(-1.14, Z0, 0.62, Z1, FLOOR + 0.01)
kit.floor(-1.45, 0.16, -1.14, 0.92, 0.44)
kit.save(out, 0.45)
