"""American fire engine, traced over photographs of American LaFrance ones: 9.1 m long, 2.5 m wide and
3 m high, with a cab for six, the panel of the pump, lockers, a bed for the hose and ladders. The four
doors of the cab and a locker of each side open."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from kit import *

out = start()
RED, WHITE_, GOLD = srgb(0xB3100F), srgb(0xF0F0EC), srgb(0xD9A928)
DARK, ALU, STEEL = srgb(0x0E0F11), srgb(0xBFC4C8), srgb(0x9BA1A6)
AXLE, R = (2.85, -2.30), 0.53
W = 1.24
BELT = 1.66


def nose(x, y, z):
    if z > 3.4:
        z -= 0.20 * abs(x / W) ** 3.5 * (z - 3.4) / 0.95
    k = 1 - 0.035 * max(0, (y - 1.75) / 1.2) ** 1.5
    return x * k, y, z


cab = bent(dice(bevel(slab([(4.36, 0.66), (4.38, 1.66), (4.12, 2.70), (3.95, 2.86), (3.10, 2.90), (2.55, 3.08), (1.18, 3.10), (1.18, 0.66)], W), 0.07, 3), 0.16), nose)
tree = BVHTree.FromBMesh(cab)
BACK = (-4.45, 0.10)
body = bevel(box((2 * W, 1.75, BACK[1] - BACK[0]), (0, 0.72 + 0.875, sum(BACK) / 2)), 0.02, 2)
btree = BVHTree.FromBMesh(body)
kit = Kit("Firetruck", (tree, btree))


def wells(z, r):
    return join(*[rod((s * 0.72, R, z), (s * 1.7, R, z), r, 48) for s in (-1, 1)])


cab = boolean(cab, wells(AXLE[0], 0.68))
room = bent(dice(slab([(4.20, 1.02), (4.22, 1.66), (4.00, 2.62), (3.88, 2.78), (3.08, 2.82), (2.52, 3.00), (1.26, 3.02), (1.26, 1.02)], W - 0.08), 0.25), nose)
FLOOR = 1.02
cab = boolean(cab, room)
body = boolean(body, wells(AXLE[1], 0.66))
body = boolean(body, box((1.34, 0.75, 4.2), (0, 2.25, -2.22)))  # bed of the hose
LOCK = [(-1.40, 0.86), (-0.10, 0.86), (-0.10, 2.10), (-1.40, 2.10)]
for s in (-1, 1):
    body = boolean(body, box((0.52, 1.26, 1.32), (s * 0.95, 1.48, -0.75)))
    body = boolean(body, prism(LOCK, "side", *sorted((s * 1.0, s * 1.4))))
STRIPE = (1.02, 1.17)
for bm in (cab, body):
    for y in (*STRIPE, BELT):
        for d in (-0.002, 0.002):
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, y + d, 0), plane_no=(0, 1, 0))
for z in np.arange(BACK[0] + 0.35, BACK[1], 0.35):
    bmesh.ops.bisect_plane(body, geom=body.verts[:] + body.edges[:] + body.faces[:], plane_co=(0, 0, float(z)), plane_no=(0, 0, 1))


def outer(p, n):
    c = RED
    if p.z > 1.1 and p.y > BELT:
        c = WHITE_
    if STRIPE[0] < p.y < STRIPE[1] and abs(n.y) < 0.6:
        c = WHITE_
    return mix(c, srgb(0x4A3A30), max(0.0, 0.95 - p.y) * 0.7 * (0.5 + noise(p, 3)))


def inner(p, n):
    if p.z < 1.1:
        return STEEL
    return srgb(0x7C7A74) if p.y > 2.6 else (srgb(0x3A3C40) if p.y > FLOOR + 0.02 else DARK)


paint = kit.skin(outer, inner)
# --- Cab: four doors, small fixed windows and a windshield in two pieces
kit.doors("Front", (1.24, 1.8, 4.02), 68)
kit.doors("Crew", (1.24, 1.8, 2.16), 72)
a = [(AXLE[0] + 0.74 * math.cos(t), R + 0.74 * math.sin(t)) for t in np.linspace(math.radians(28), math.radians(80), 8)]
front = [(4.02, 0.88), *a, (2.98, 2.72), (3.78, 2.72), (3.90, 2.48), (4.02, 1.78)]
crew = [(1.32, 0.84), (2.06, 0.84), (2.16, 1.06), (2.16, 2.94), (1.32, 2.94)]
wf = rounded([(3.06, 1.80), (3.93, 1.80), (3.83, 2.42), (3.70, 2.62), (3.06, 2.62)], 0.05)
wc = rounded([(1.42, 1.80), (2.06, 1.80), (2.06, 2.74), (1.42, 2.74)], 0.05)
cab = kit.leaf(cab, "Front", front, wf, "side", (1.13, 1.5), paint, tree, both=True, lift=-0.02)
cab = kit.leaf(cab, "Crew", crew, wc, "side", (1.13, 1.5), paint, tree, both=True, lift=-0.02)
small = rounded([(2.36, 1.86), (2.80, 1.86), (2.80, 2.62), (2.36, 2.62)], 0.05)
for s in (-1, 1):
    cab = boolean(cab, prism(small, "side", *sorted((s * 0.9, s * 1.5))))
sheet = project(small, "side", -0.02, 0.3, on=tree)
kit.pane("Small", sheet, both=True)
kit.add(line(small, "side", 0.028, 0.006, True, 0.08, on=tree), RUBBER, both=True)
for part, s in (("L", 1), ("R", -1)):
    shield = [(s * 0.035, 1.80), (s * 1.10, 1.80), (s * 1.04, 2.62), (s * 0.035, 2.62)]
    shield = rounded(shield, 0.07)
    cab = boolean(cab, prism(shield, "front", 3.70, 4.6))
    kit.window("Windshield" + part, shield, "front", tree, lift=-0.015, frame=0.036)
kit.add(cab, mat="paint.gloss", smooth=40, paint=paint, ao=0.7)

# --- Front: grille, lamps, bumper with its siren
grille = rounded([(-0.60, 1.02), (0.60, 1.02), (0.62, 1.52), (-0.62, 1.52)], 0.04)
kit.add(project(grille, "front", 0.006, on=tree), srgb(0x050505))
kit.add(line(grille, "front", 0.05, 0.024, True, on=tree), CHROME, "gunmetal.chrome")
for k in range(9):
    kit.add(line([(-0.60, 1.06 + k * 0.053), (0.60, 1.06 + k * 0.053)], "front", 0.026, 0.020, on=tree), CHROME, "gunmetal.chrome")
lamp = rounded([(0.68, 1.06), (1.12, 1.06), (1.12, 1.50), (0.68, 1.50)], 0.03)
kit.add(project(lamp, "front", 0.008, on=tree), srgb(0x33363A), "gunmetal", both=True)
kit.add(line(lamp, "front", 0.035, 0.020, True, on=tree), CHROME, "gunmetal.chrome", both=True)
for x, y, c in ((0.80, 1.17, 0xFFF4DA), (1.00, 1.17, 0xFFF4DA), (0.80, 1.37, 0xE89018), (1.00, 1.37, 0xE01512)):
    h = tree.ray_cast(V((x, y, 6)), V((0, 0, -1)))
    kit.add(lathe([(0.01, 0.082), (0.022, 0.078), (0.03, 0.045), (0.032, 0)], h[0], h[0] + h[1], 24, False), srgb(c), "resin.glow" if c == 0xFFF4DA else "resin.glass", ao=0, both=True)
kit.add(bevel(prism([(-1.24, 4.25), (1.24, 4.25), (1.24, 4.50), (0.95, 4.72), (-0.95, 4.72), (-1.24, 4.50)], "top", 0.62, 0.94), 0.02), CHROME, "gunmetal.chrome")
kit.add(box((2.3, 0.02, 0.42), (0, 0.945, 4.48)), STEEL, "gunmetal")
for x in (-0.62, 0.62):
    kit.add(rod((x, 0.78, 4.715), (x, 0.78, 4.735), 0.085, 24), DARK, "gunmetal")
    kit.add(rod((x, 0.78, 4.735), (x, 0.78, 4.742), 0.065, 24), srgb(0xE8EDF0), "gunmetal.chrome")
kit.add(lathe([(0, 0.05), (0.05, 0.14), (0.20, 0.155), (0.24, 0.13), (0.26, 0.05)], (-0.95, 1.08, 4.36), (-0.95, 1.08, 4.7), 28), CHROME, "gunmetal.chrome")
for r in (0.05, 0.09, 0.125):
    kit.add(tube([(-0.95 + r * math.cos(t), 1.08 + r * math.sin(t), 4.61) for t in np.linspace(0, math.tau, 25)], 0.006, 5), DARK)
bell = lathe([(0, 0.10), (0.02, 0.098), (0.08, 0.070), (0.14, 0.055), (0.18, 0.03), (0.19, 0)], (0.95, 0.97, 4.45), (0.95, 1.2, 4.45), 28)
kit.add(bell, GOLD, "gunmetal.chrome")
for x in (-0.95, 0.12):
    kit.add(tube([(x, 1.72, 4.40), (x + 0.12, 1.80, 4.37), (x + 0.62, 2.12 if x < 0 else 2.15, 4.27)], 0.013, 6), RUBBER)
kit.add(tube([(1.22, 1.90, 3.98), (1.42, 1.95, 4.12), (1.50, 2.0, 4.12)], 0.016, 6), DARK, part="Front", both=True)
kit.add(bevel(box((0.24, 0.52, 0.09), (1.50, 2.14, 4.12)), 0.03, 3), WHITE_, "paint.gloss", part="Front", both=True)
kit.add(box((0.20, 0.46, 0.004), (1.50, 2.14, 4.072)), CHROME, "gunmetal.chrome", part="Front", both=True)
for part, z in (("Front", 3.10), ("Crew", 1.44)):
    kit.add(box((0.03, 0.10, 0.13), (1.252, 1.42, z), 0.01), CHROME, "gunmetal.chrome", part=part, both=True)
for z in (2.24, 2.92):  # rails to climb
    kit.add(tube([(1.23, 1.75, z), (1.30, 1.75, z), (1.28, 2.55, z), (1.20, 2.55, z)], 0.016, 8), CHROME, "gunmetal.chrome", both=True)
for k in range(5):  # grille of the engine, between both doors
    kit.add(line([(2.30, 1.40 + k * 0.045), (2.86, 1.40 + k * 0.045)], "side", 0.022, 0.012, on=tree), CHROME, "gunmetal.chrome", both=True)
for zc, tr, r in ((AXLE[0], tree, 0.70), (AXLE[1], btree, 0.68)):
    lip = [(zc + r * math.cos(t), R + r * math.sin(t)) for t in np.linspace(math.radians(12), math.radians(168), 40)]
    kit.add(line(lip, "side", 0.085, 0.020, on=tr), CHROME, "gunmetal.chrome", both=True)
    liner = rod((0.73, R, zc), (1.20, R, zc), r - 0.015, 36)
    bmesh.ops.delete(liner, geom=[f for f in liner.faces if f.normal.x > 0.9], context="FACES")
    bmesh.ops.reverse_faces(liner, faces=liner.faces)
    bmesh.ops.bisect_plane(liner, geom=liner.verts[:] + liner.edges[:] + liner.faces[:], plane_co=(0, 0.68, 0), plane_no=(0, -1, 0), clear_outer=True)
    kit.add(liner, DARK, both=True)
kit.add(box((1.3, 0.34, 8.4), (0, 0.62, 0.0)), DARK)
for text, size, z, y, part in (("CITY FIRE", 0.15, 3.42, 1.56, "Front"), ("RESCUE", 0.12, 3.46, 1.40, "Front"), ("ENGINE", 0.10, 1.74, 1.52, "Crew"), ("9", 0.24, 1.74, 1.34, "Crew")):
    kit.words(text, size, z, y, GOLD, 1.05, part, on=tree, lift=0.005)

# --- Panel of the pump
kit.add(box((2.30, 2.05, 1.06), (0, 0.72 + 1.025, 0.64), 0.01), STEEL, "gunmetal")
for s in (1, -1):
    x = s * 1.16
    face = box((0.012, 1.30, 0.94), (x, 1.62, 0.64), 0.004)
    kit.add(face, srgb(0x2A2D30), "gunmetal")
    for i in range(4):
        for j in range(2):
            at = V((x + s * 0.006, 2.08 - j * 0.23, 0.30 + i * 0.225))
            r = 0.095 if j == 0 and i < 2 else 0.075
            kit.add(rod(at, at + V((s * 0.03, 0, 0)), r, 24), CHROME, "gunmetal.chrome")
            kit.add(rod(at + V((s * 0.03, 0, 0)), at + V((s * 0.032, 0, 0)), r * 0.86, 24), srgb(0xF2F2EA))
            needle = box((0.003, 0.007, r * 0.95), (0, 0, r * 0.3))
            needle.transform(Matrix.Translation(at + V((s * 0.035, 0, 0))) @ rot("x", 40 + 47 * i + 70 * j))
            kit.add(needle, srgb(0xC01810))
    for i in range(5):  # levers
        z = 0.26 + i * 0.19
        kit.add(rod((x, 1.62, z), (x + s * 0.09, 1.62, z), 0.012, 8), CHROME, "gunmetal.chrome")
        kit.add(rod((x + s * 0.09, 1.62, z - 0.035), (x + s * 0.09, 1.62, z + 0.035), 0.018, 10), srgb([0xC01810, 0x1A55B0, 0xE0B010, 0x2C8A40, 0xE8E8E8][i]))
    for z, y, r in ((0.34, 1.30, 0.075), (0.64, 1.30, 0.075), (0.94, 1.30, 0.075), (0.42, 1.00, 0.12), (0.86, 1.00, 0.12)):  # outlets
        kit.add(rod((x, y, z), (x + s * 0.07, y, z), r * 0.86, 24), CHROME, "gunmetal.chrome")
        kit.add(rod((x + s * 0.07, y, z), (x + s * 0.12, y, z), r, 24), CHROME, "gunmetal.chrome")
        for k in range(3):
            t = math.tau * k / 3 + 0.4
            kit.add(rod((x + s * 0.095, y + r * math.cos(t), z + r * math.sin(t)), (x + s * 0.095, y + r * 1.35 * math.cos(t), z + r * 1.35 * math.sin(t)), 0.012, 8), CHROME, "gunmetal.chrome")
    kit.add(box((0.24, 0.03, 1.02), (s * 1.18, 0.76, 0.64), 0.006), ALU, "gunmetal")

# --- Lockers, bed and ladders
kit.add(body, mat="paint.gloss", smooth=40, paint=paint, ao=0.6)
kit.doors("Locker", (1.235, 1.5, -0.10), 100)
door = bevel(box((0.045, 1.23, 1.29), (1.215, 1.48, -0.75)), 0.008)
for y in STRIPE:
    for d in (-0.002, 0.002):
        bmesh.ops.bisect_plane(door, geom=door.verts[:] + door.edges[:] + door.faces[:], plane_co=(0, y + d, 0), plane_no=(0, 1, 0))
kit.add(door, mat="paint.gloss", part="Locker", both=True, paint=lambda p, n: (WHITE_ if STRIPE[0] < p.y < STRIPE[1] else RED) if n.x * p.x > 0 else STEEL)
for z0, z1, y0, y1 in ((-2.95, -1.45, 1.35, 2.42), (-4.36, -3.05, 0.80, 1.55), (-4.36, -3.05, 1.60, 2.42), (-0.10, -1.40, 2.13, 2.42)):
    kit.add(line(rounded([(z0, y0), (z1, y0), (z1, y1), (z0, y1)], 0.03), "side", 0.014, 0.004, True, 0.2, on=btree), GAP, both=True)
    m = (z1 - 0.14, y0 + 0.14)
    kit.add(rod((1.235, m[1], m[0]), (1.255, m[1], m[0]), 0.055, 20), CHROME, "gunmetal.chrome", both=True)
kit.add(rod((1.235, 1.60, -1.22), (1.262, 1.60, -1.22), 0.055, 20), CHROME, "gunmetal.chrome", part="Locker", both=True)
kit.words("FIRE", 0.30, -2.20, 1.98, GOLD, 1.1, on=btree, lift=0.006)
kit.words("RESCUE", 0.17, -2.20, 1.68, GOLD, 1.1, on=btree, lift=0.006)
kit.words("911", 0.28, -3.72, 2.02, GOLD, 1.1, on=btree, lift=0.006)
for s in (1, -1):  # inside the lockers
    x = s * 0.95
    kit.add(box((0.50, 0.02, 1.30), (x, 1.46, -0.75)), ALU, "gunmetal")
    for k in range(3):
        z = -1.18 + k * 0.24
        kit.add(lathe([(0, 0.0), (0.0, 0.075), (0.42, 0.075), (0.49, 0.03), (0.52, 0.03)], (x + s * 0.05, 0.87, z), (x + s * 0.05, 1.4, z), 18), srgb([0xC01810, 0xC01810, 0xE8C020][k]), "paint.gloss")
        kit.add(tube([(x + s * 0.05, 1.37, z), (x + s * 0.13, 1.36, z), (x + s * 0.15, 1.20, z + 0.02), (x + s * 0.14, 1.02, z + 0.03)], 0.012, 6), DARK, "plain.rubber")
    roll = tube([(x + s * 0.12, 1.12 + r * math.sin(t), -0.36 + r * math.cos(t)) for t, r in ((q, 0.03 + 0.0063 * q) for q in np.linspace(0, math.tau * 5, 110))], 0.017, 6, 1.0)
    kit.add(roll, srgb(0xD8CFA8), "cloth")
    for k in range(4):  # helmets and tools over the shelf
        z = -1.20 + k * 0.29
        kit.add(lathe([(0, 0.15), (0.015, 0.15), (0.02, 0.115), (0.09, 0.10), (0.14, 0.05), (0.15, 0)], (x, 1.475, z), (x, 1.7, z), 18), srgb([0xE0B818, 0xC01810, 0xE0B818, 0x1A1A1C][k]), "paint.gloss")
    kit.add(rod((x + s * 0.12, 1.72, -1.34), (x + s * 0.12, 1.72, -0.40), 0.016, 8), srgb(0xD8A838), "wood")
    kit.add(prism([(-0.48, 1.62), (-0.36, 1.60), (-0.33, 1.72), (-0.36, 1.84), (-0.48, 1.80), (-0.50, 1.72)], "side", x + s * 0.105, x + s * 0.135), srgb(0xB01010), "gunmetal")
    kit.add(box((0.02, 0.05, 0.9), (x, 2.08, -0.75)), srgb(0xFFFFFF), "resin.glow", ao=0)
rng = np.random.default_rng(3)
for row in range(5):  # folded hose
    for lay in range(5):
        x = -0.50 + row * 0.25
        y = 1.90 + lay * 0.082
        path = [(x + 0.10 * math.sin(i * 0.9 + row), y + 0.012 * math.sin(i * 1.7 + lay), -4.2 + i * 0.40) for i in range(11)]
        kit.add(tube(path, 0.075, 6, 0.55), srgb([0xD9D2B4, 0xE0B830, 0xD9D2B4][row % 3]) if lay else srgb(0xC8C0A0), "cloth")


def ladder(x, y, z0, z1, wide, upright, c=ALU):
    """Along the truck; `upright`: on its side, hanging from the wall."""
    at = (lambda a, z: (x, y + a, z)) if upright else (lambda a, z: (x + a, y, z))
    parts = [tube([at(s * wide / 2, z0), at(s * wide / 2, z1)], 0.028, 6) for s in (-1, 1)]
    n = int((z1 - z0) / 0.32)
    parts += [rod(at(-wide / 2, z0 + (i + 0.5) * (z1 - z0) / n), at(wide / 2, z0 + (i + 0.5) * (z1 - z0) / n), 0.016, 8) for i in range(n)]
    kit.add(join(*parts), c, "gunmetal")


ladder(-1.30, 2.05, -4.30, -1.50, 0.42, True)
ladder(-1.37, 2.05, -4.20, -1.60, 0.36, True)
for s in (-1, 1):
    ladder(s * 0.62, 2.60, -4.40, 0.60, 0.44, False)
for z in (-4.1, -1.9, 0.3):
    kit.add(box((2.2, 0.06, 0.08), (0, 2.53, z), 0.01), STEEL, "gunmetal")
    for s in (-1, 1):
        kit.add(box((0.05, 0.12, 0.08), (s * 1.08, 2.46, z), 0.01), STEEL, "gunmetal")
kit.add(rod((0, 2.75, 0.62), (0, 3.02, 0.62), 0.07, 16), RED, "paint.gloss")  # water cannon
kit.add(rod((0, 3.02, 0.35), (0, 3.20, 1.15), 0.055, 16, 0.035), CHROME, "gunmetal.chrome")
kit.add(rod((0, 3.20, 1.15), (0, 3.23, 1.28), 0.055, 16), DARK)
# Behind: step, rails, lamps and stripes
kit.add(box((2.40, 0.06, 0.42), (0, 0.72, -4.65), 0.01), ALU, "gunmetal")
for s in (-1, 1):
    kit.add(tube([(s * 1.14, 1.0, -4.46), (s * 1.14, 1.0, -4.54), (s * 1.14, 2.35, -4.54), (s * 1.14, 2.35, -4.46)], 0.02, 8), CHROME, "gunmetal.chrome")
    for y, c in ((0.98, 0xD8DCDD), (1.14, 0xD9720A), (1.30, 0xB01010)):
        kit.add(box((0.17, 0.14, 0.04), (s * 0.98, y, -4.46), 0.012), srgb(c), "resin.glass")
for k in range(-5, 6):
    x = k * 0.17
    for s in (1,):
        q = prism([(x - 0.085, 1.42), (x, 1.42), (x + 0.085, 1.62), (x, 1.62)], "front", -4.456, -4.450)
        kit.add(q, srgb(0xE8D020))
bm = letters("KEEP BACK 300 FEET", 0.13, (0, 0), 1.05)
bm.transform(Matrix.Translation(V((0, 1.80, -4.457))) @ rot("y", 180))
kit.add(bm, WHITE_)

# --- Light bar
kit.add(bevel(box((1.90, 0.05, 0.36), (0, 2.945, 3.45)), 0.015), srgb(0x202224))
kit.flash("LightsA", srgb(0xFF1B14), (-0.7, 3.15, 3.5), [bevel(box((0.40, 0.15, 0.32), (x, 3.04, 3.45)), 0.03) for x in (-0.72, -0.28)] + [box((0.05, 0.14, 0.24), (-1.23, 2.30, -4.2), 0.015)])
kit.flash("LightsB", srgb(0xFF1B14), (0.7, 3.15, 3.5), [bevel(box((0.40, 0.15, 0.32), (x, 3.04, 3.45)), 0.03) for x in (0.72, 0.28)] + [box((0.05, 0.14, 0.24), (1.23, 2.30, -4.2), 0.015)])

# --- Inside of the cab
SEAT = srgb(0x2C2E33)
kit.add(box((2.26, 0.012, 2.9), (0, FLOOR + 0.006, 2.72)), srgb(0x1A1B1D), "plain.rubber")
for s in (1, -1):
    seat(kit, (s * 0.72, FLOOR, 3.22), 0.52, SEAT, 0.72)
    seat(kit, (s * 0.80, FLOOR, 1.62), 0.50, SEAT, 0.72)
    seat(kit, (s * 0.26, FLOOR, 1.62), 0.50, SEAT, 0.72)
    for x in (0.80, 0.26):  # air bottles behind the seats
        kit.add(lathe([(0, 0.0), (0.0, 0.08), (0.48, 0.08), (0.55, 0.03), (0.58, 0.03)], (s * x, FLOOR + 0.50, 1.36), (s * x, FLOOR + 1.1, 1.33), 16), srgb(0xE0B818), "paint.gloss")
kit.add(bevel(box((0.72, 0.52, 1.50), (0, FLOOR + 0.26, 2.95)), 0.05, 3), srgb(0x26282C))  # engine
kit.add(bevel(prism([(4.18, 1.10), (4.20, 1.68), (4.02, 1.76), (3.86, 1.70), (3.82, 1.50), (3.98, 1.20)], "side", -1.10, 1.10), 0.02), srgb(0x232529))
gauges(kit, (0.72, 1.635, 3.815), 0.40)
steering(kit, (0.72, 1.62, 3.62), -48, 0.23)
kit.add(box((0.55, 0.20, 0.03), (0, 1.62, 3.82), 0.01), srgb(0x0A0B0C))
for k in range(8):
    kit.add(box((0.045, 0.035, 0.012), (-0.21 + k * 0.06, 1.66, 3.80), 0.004), srgb([0xE01512, 0x38D060, 0xE8A010, 0xE8E8E8][k % 4]), "resin.glow", ao=0)
kit.lamp((1.0, 0.95, 0.88), (0, 2.75, 2.2), 3.2)

big_wheel(kit, "Wheel", R, 0.30, srgb(0xD0D4D8))
big_wheel(kit, "Twin", R, 0.28, srgb(0xD0D4D8), True)
kit.wheels("Wheel", [(s * 1.06, R, AXLE[0]) for s in (1, -1)])
kit.wheels("Twin", [(s * 1.08, R, AXLE[1]) for s in (1, -1)])
kit.solid((-W, 0.4, 4.05), (W, 1.75, 4.72))
kit.solid((-W, 0.4, 1.18), (W, FLOOR, 4.05))
kit.solid((-1.18, 2.85, 1.18), (1.18, 3.10, 3.9))
kit.solid((-W, 0.4, BACK[0] - 0.2), (W, 2.60, 1.18))
kit.solid((-W, FLOOR, 1.18), (W, 3.10, 1.30))
for s, a0, a1 in (("L", 1.14, 1.25), ("R", -1.25, -1.14)):
    kit.solid((a0, FLOOR, 2.18), (a1, 1.84, 2.96))
    kit.solid((a0, 1.0, 2.98), (a1, 1.78, 4.02), "Front" + s)
    kit.solid((a0, 0.84, 1.32), (a1, 1.78, 2.16), "Crew" + s)
kit.save(out, 0.45)
