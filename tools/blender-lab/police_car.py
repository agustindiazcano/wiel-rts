"""Police sedan, from photographs. The body and what every sedan has are in `coach.py`."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import coach
from coach import *

out = start()
body = arches(body)
# --- Body: wheel arches, and the white doors between two cuts
DOOR0, DOOR1, REAR = 1.12, 0.03, -1.02


def livery(p, n):
    white = REAR + 0.01 < p.z < DOOR0 - 0.001 and p.y > 0.30 and (abs(p.x) > 0.70)
    c = WHITE if white else BLACK
    if p.y < 0.30:
        c = srgb(0x111214)
    return mix(c, srgb(0x7A6A55), max(0.0, 0.62 - p.y) * 0.55 * (0.6 + noise(p, 4)))


for z in (REAR + 0.008, REAR + 0.012, DOOR0 - 0.003, DOOR0 + 0.003):
    bmesh.ops.bisect_plane(body, geom=body.verts[:] + body.edges[:] + body.faces[:], plane_co=(0, 0, z), plane_no=(0, 0, 1))
for y in (0.298, 0.302):
    bmesh.ops.bisect_plane(body, geom=body.verts[:] + body.edges[:] + body.faces[:], plane_co=(0, y, 0), plane_no=(0, 1, 0))
outward(body)
add(body, mat="paint.gloss", smooth=40, paint=livery)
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

Z = 2.83
for x in (-0.30, 0.30):
    add(tube([(x, 0.30, 2.55), (x, 0.31, Z - 0.02), (x, 0.36, Z + 0.02), (x, 0.72, Z + 0.02), (x, 0.80, Z - 0.03)], 0.026, 10), srgb(0x101113))
    add(box((0.05, 0.42, 0.018), (x, 0.55, Z + 0.05), 0.006), RUBBER)
for y in (0.42, 0.58, 0.73):
    add(rod((-0.31, y, Z + 0.015), (0.31, y, Z + 0.015), 0.021, 12), srgb(0x101113))
add(tube([(-0.30, 0.46, Z), (-0.62, 0.47, Z - 0.03), (-0.76, 0.50, Z - 0.12), (-0.78, 0.60, Z - 0.14), (-0.62, 0.68, Z - 0.03), (-0.30, 0.69, Z)], 0.018, 10), srgb(0x101113), both=True)


liners()
wipers()
front()
rear()
mirrors()
wheel()
# --- Spotlights and antennas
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

write(out / "police_car.glb", pieces, reach=0.35, dark=0.30)
