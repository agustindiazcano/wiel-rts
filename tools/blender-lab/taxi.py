"""Yellow cab, from photographs of the ones of New York: the sedan of `coach.py`, hollow, with four doors
that open, its panes and its inside, partition included."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from kit import *

out = start()
kit = Kit("Taxi", (smooth_body, smooth_cab))
YELLOW, TRIM, LINING = srgb(0xF2A90A), srgb(0x34353A), srgb(0x77736B)
DARK = srgb(0x0B0C0D)

# --- Outside, inside, and the holes between them
hull = arches(body)
hollow = cab.copy()
hollow.transform(Matrix.Translation(V((0, -0.045, -0.35))) @ Matrix.Diagonal((0.925, 1, 0.955, 1)) @ Matrix.Translation(V((0, 0, 0.35))))
well = prism([(1.00, 0.34), (1.00, 0.92), (-1.12, 0.92), (-1.12, 0.62), (-0.74, 0.50), (-0.70, 0.34)], "side", -0.895, 0.895)
hull = boolean(hull, closed(cab), "UNION")
hull = boolean(hull, well)
hull = boolean(hull, closed(hollow))

SIDE0 = [(1.12, 0.36), (1.12, 0.90), (1.09, 0.972), (0.885, 1.005), (0.31, 1.362), (0.19, 1.408), (0.034, 1.408), (0.034, 0.352), (1.04, 0.352)]
arch = [(AXLES[1] + 0.47 * math.cos(a), TIRE + 0.47 * math.sin(a)) for a in np.linspace(math.radians(20), math.radians(66), 8)]
SIDE1 = [(0.026, 0.352), (0.026, 1.408), (-0.815, 1.408), (-0.985, 1.17), (-0.985, 1.02), (-1.02, 0.975), (-1.02, 0.84), *arch[::-1], (-0.73, 0.352)]
FRONT = rounded([(0.80, 1.035), (0.085, 1.04), (0.085, 1.375), (0.17, 1.375), (0.27, 1.325)], 0.035)
BACK = rounded([(-0.030, 1.04), (-0.930, 1.055), (-0.930, 1.16), (-0.79, 1.372), (-0.030, 1.372)], 0.045)
fw = rounded([(-0.735, 1.012), (0.735, 1.012), (0.575, 1.385), (-0.575, 1.385)], 0.07)
bw = rounded([(-0.72, 1.065), (0.72, 1.065), (0.56, 1.375), (-0.56, 1.375)], 0.07)


def yellow(p, n):
    c = YELLOW if p.y > 0.30 else srgb(0x111214)
    return mix(c, srgb(0x6A5A45), max(0.0, 0.62 - p.y) * 0.5 * (0.6 + noise(p, 4)))


def lining(p, n):
    if p.y > 1.30 or n.y < -0.6:
        return LINING
    return TRIM if p.y > 0.42 else DARK


paint = kit.skin(yellow, lining)
kit.doors("Front", (0.955, 0.66, 1.12), 62)
kit.doors("Back", (0.965, 0.66, 0.026), 60)
for part, edge, window in (("Front", SIDE0, FRONT), ("Back", SIDE1, BACK)):
    leaf = boolean(hull.copy(), prism(grown(edge, -0.003), "side", 0.40, 1.3), "INTERSECT")
    leaf = boolean(leaf, prism(window, "side", 0.3, 1.4))
    kit.add(leaf, mat="paint.gloss", part=part, smooth=40, paint=paint, both=True)
    kit.pane(part + "Glass", project(window, "side", -0.012, 0.10, on=smooth_cab), part, both=True)
    kit.add(line(window, "side", 0.020, 0.0055, True, 0.03, on=smooth_cab), RUBBER, part=part, both=True)
    for s in (0.40, -1.3):
        hull = boolean(hull, prism(grown(edge, 0.003), "side", s, s + 0.9))
hull = boolean(hull, prism(fw, "front", 0.12, 1.5))
hull = boolean(hull, prism(bw, "front", -2.1, -0.98))
kit.add(hull, mat="paint.gloss", smooth=40, paint=paint)
kit.pane("Windshield", project(fw, "front", -0.010, 0.10, on=smooth_cab))
kit.pane("RearGlass", project(bw, "back", -0.010, 0.10, on=smooth_cab))
kit.add(line(fw, "front", 0.03, 0.005, True, on=smooth_cab), RUBBER)
kit.add(line(bw, "back", 0.028, 0.005, True, on=smooth_cab), RUBBER)
kit.add(line([(-0.70, 1.055), (-0.70, 1.372)], "side", 0.022, -0.004, on=smooth_cab), RUBBER, part="Back", both=True)

# --- Outside details
liners(YELLOW)
front()
rear(("7N46 T", "TAXI"))
n = len(coach.pieces)
mirrors(YELLOW)
for p in coach.pieces[n:]:  # they go with the doors
    p.node = kit.node("FrontL" if next(iter(p.bm.verts)).co.x > 0 else "FrontR")
wipers()
kit.add(tube([(0.875, 0.34, 0.03), (0.870, 0.92, 0.03), (0.755, 1.02, 0.03), (0.590, 1.405, 0.03)], 0.034, 8), TRIM, both=True)  # the pillar between the doors
add(line([(0.68, 1.03), (0.70, 1.7), (0.63, 2.25), (0.52, 2.47)], "top", 0.008), GAP, both=True)
add(line([(0.70, -1.93), (0.70, -2.45), (0.66, -2.62)], "top", 0.008), GAP, both=True)
add(slab([(1.16, 0.955), (0.98, 0.985), (0.98, 0.995), (1.16, 0.968)], 0.66, 0.002), srgb(0x0A0A0B))
for part, a, b, z in (("Front", 1.09, 0.06, 0.16), ("Back", 0.0, -0.72, -0.86)):
    kit.add(line([(a, 0.555), (b, 0.555)], "side", 0.050, 0.010), srgb(0xD8950A), part=part, both=True)
    kit.add(line([(a, 0.528), (b, 0.528)], "side", 0.004, 0.011), GAP, part=part, both=True)
    kit.add(project(rounded([(z - 0.085, 0.845), (z + 0.085, 0.845), (z + 0.085, 0.885), (z - 0.085, 0.885)], 0.015), "side", 0.004), GAP, part=part, both=True)
    kit.add(box((0.022, 0.022, 0.15), (0.985, 0.868, z), 0.008), RUBBER, part=part, both=True)
kit.words("TAXI", 0.24, 0.60, 0.725, srgb(0x0A0A0A), 1.15, "Front")
kit.words("$3.00 FIRST 1/5 MILE", 0.042, -0.36, 0.775, srgb(0x0A0A0A), 1.0, "Back")
kit.words("$0.50 EACH ADDITIONAL 1/5", 0.036, -0.36, 0.725, srgb(0x0A0A0A), 1.0, "Back")
kit.words("7N46", 0.13, -2.05, 0.82, srgb(0x0A0A0A))
for part, z0, z1 in (("Front", 1.085, 0.06), ("Back", 0.0, -0.98)):  # two rows of checkers under the windows
    n = int((z0 - z1) / 0.052)
    for k in range(n):
        for row in range(2):
            z, y = z0 - (k + 0.5) * (z0 - z1) / n, 0.918 - row * 0.024 - 0.012
            if (k + row) % 2 == 0:
                w = (z0 - z1) / n / 2
                kit.add(project([(z - w, y - 0.012), (z + w, y - 0.012), (z + w, y + 0.012), (z - w, y + 0.012)], "side", 0.004, 0.2), srgb(0x0A0A0A), part=part, both=True)

# The sign of the roof, with its number
kit.add(box((0.86, 0.022, 0.30), (0, 1.480, -0.32), 0.008), DARK)
sign = prism([(-0.40, 1.49), (0.40, 1.49), (0.34, 1.64), (-0.34, 1.64)], "front", -0.42, -0.22)
kit.add(bevel(sign, 0.012), srgb(0xFFE9B0), "resin.glow", ao=0)
for turn in (0, 180):
    for text, size, x in (("TAXI", 0.125, 0.0), ("OFF", 0.045, -0.28), ("DUTY", 0.045, 0.28)):
        bm = letters(text, size, (x, 1.562), 1.05)
        bm.transform(Matrix.Translation(V((0, 0, -0.32))) @ rot("y", turn) @ Matrix.Translation(V((0, 0, 0.103))))
        kit.add(bm, srgb(0x0A0A0A))

# --- Inside
kit.add(box((1.66, 0.02, 1.68), (0, 0.352, 0.13)), srgb(0x141416), "cloth")
for x in (0.40, -0.40):
    seat(kit, (x, 0.35, 0.22), 0.54, srgb(0x1B1C20), 0.56)
kit.add(box((1.46, 0.17, 0.52), (0, 0.60, -0.60), 0.06, 3), srgb(0x17181B), "resin")
rest = box((1.42, 0.56, 0.15), (0, 0.28, 0), 0.06, 3)
rest.transform(Matrix.Translation(V((0, 0.60, -0.86))) @ rot("x", -20))
kit.add(rest, srgb(0x17181B), "resin")
for x in (-0.36, 0.36):
    seam = tube([(x, 0.655, -0.36), (x, 0.690, -0.55), (x, 0.690, -0.74)], 0.006, 5)
    kit.add(seam, srgb(0x08080A))
dash = prism([(1.02, 0.62), (1.02, 0.965), (0.86, 0.985), (0.72, 0.965), (0.66, 0.91), (0.70, 0.78), (0.80, 0.64)], "side", -0.80, 0.80)
kit.add(bevel(dash, 0.02), srgb(0x232428), "plain")
gauges(kit, (0.40, 0.895, 0.672))
steering(kit, (0.40, 0.885, 0.50))
kit.add(box((0.30, 0.17, 0.02), (0, 0.84, 0.672), 0.01), srgb(0x060607))
for y in (0.80, 0.84, 0.88):
    kit.add(box((0.20, 0.022, 0.012), (0, y, 0.660), 0.003), srgb(0x3A3C40))
meter = box((0.17, 0.075, 0.10), (0, 1.02, 0.74), 0.012)
kit.add(meter, DARK)
bm = letters("3.00", 0.046, (0, 0))
bm.transform(Matrix.Translation(V((0, 1.02, 0.688))) @ rot("y", 180))
kit.add(bm, srgb(0xFF2A12), "resin.glow", ao=0)
# Partition: a frame, a pane and the box for the money
kit.add(box((1.40, 0.36, 0.022), (0, 0.80, -0.115), 0.006), srgb(0x26272B))
for x in (-0.60, 0.0, 0.60):
    kit.add(box((0.026, 0.37, 0.026), (x, 1.165, -0.115), 0.004), srgb(0x8A8E93), "gunmetal")
kit.add(box((1.22, 0.026, 0.026), (0, 1.35, -0.115), 0.004), srgb(0x8A8E93), "gunmetal")
kit.add(box((0.24, 0.12, 0.09), (0, 0.93, -0.145), 0.01), srgb(0x55585C), "gunmetal")
sheet = bmesh.new()
sheet.faces.new([sheet.verts.new(p) for p in ((-0.60, 0.98, -0.115), (0.60, 0.98, -0.115), (0.60, 1.34, -0.115), (-0.60, 1.34, -0.115))])
sheet.normal_update()
kit.pane("Partition", sheet, tint=srgb(0xD5DEDA))
kit.add(box((0.24, 0.06, 0.02), (0, 1.33, 0.36), 0.015), srgb(0x0A0A0B))  # inner mirror
kit.add(box((0.21, 0.042, 0.004), (0, 1.33, 0.348)), CHROME, "gunmetal.chrome")
for part, z in (("Front", 0.52), ("Back", -0.42)):  # armrests
    kit.add(box((0.07, 0.05, 0.42), (0.865, 0.745, z), 0.02), srgb(0x232428), part=part, both=True)
    kit.add(box((0.012, 0.03, 0.09), (0.888, 0.83, z + 0.13), 0.005), CHROME, "gunmetal.chrome", part=part, both=True)

wheel("Taxi_Wheel", 0x2A2C2F)
kit.wheels("Wheel", [(s * TRACK, TIRE, z) for z in AXLES for s in (1, -1)])
kit.solid((-0.95, 0.2, 1.02), (0.95, 0.98, 2.66))
kit.solid((-0.95, 0.2, -2.70), (0.95, 1.03, -1.00))
kit.solid((-0.92, 0.2, -1.00), (0.92, 0.36, 1.02))
kit.solid((-0.66, 1.40, -0.98), (0.66, 1.47, 0.24))
for s, x0, x1 in (("L", 0.86, 0.98), ("R", -0.98, -0.86)):
    kit.solid((x0, 0.31, 0.03), (x1, 1.00, 1.12), "Front" + s)
    kit.solid((x0, 0.31, -1.02), (x1, 1.00, 0.03), "Back" + s)
kit.save(out)
