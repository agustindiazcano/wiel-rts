"""American ambulance, type III: the cab of a heavy van with a box behind, 6.9 m long, 2.4 m wide and
2.8 m high. White with a red band, as in the photographs, with stripes that shine behind.
Its cab doors, its side door and its two back doors open, and it can be walked into."""

from studio import *

m = Model("StudioAmbulance", "kit")
WHITE, RED, BLUE, YELLOW, GAP = "#E9ECED", "#B0121A", "#123F96", "#E6C515", "#08090A"
AXLE, R = (2.42, -1.95), 0.395
W, B, T, Z0, Z1, FLOOR = 1.20, 0.56, 2.78, -3.50, 1.16, 0.86

# --- The cab
m.curve("half", (1.0, 0.990), (2.2, 0.988), (2.7, 0.965), (3.0, 0.925), (3.3, 0.86))
m.curve("belt", (0.40, 0.945), (0.62, 0.985), (0.85, 1.0), (1.05, 1.0), (1.26, 0.978), (1.60, 0.925), (2.10, 0.825))
m.curve("hood", (1.0, 1.30), (2.40, 1.265), (2.75, 1.205), (3.0, 1.150), (3.15, 1.095), (3.30, 1.00))
m.curve("face", (0.40, 3.20), (0.62, 3.27), (0.90, 3.275), (1.02, 3.255), (1.12, 3.20))
m.curve("shield", (1.05, 2.70), (1.24, 2.545), (1.50, 2.355), (1.80, 2.120), (1.98, 1.965), (2.10, 1.84))
m.curve("roof", (1.0, 2.105), (1.5, 2.100), (1.8, 2.075), (2.1, 2.02))
zz = "k = abs(x); zz = z + if(z > 2.5, 0.17*(k/0.9)^3*((z - 2.5)/0.8)^1.3, 0);"
flank = f(zz + "k - half(zz)*belt(y)", True)
# The arches of the wheels stand out a little
swell = "r = hypot(z - 2.42, y - 0.415); 0.016*step(0.545, 0.470, r)*(abs(x) > 0.6)*(z > 1.1)"
nose = meet(meet(flank, f(zz + "y - hood(zz) + 0.035*(k/0.9)^2.4 - 0.022*step(0.42, 0.34, k)*step(2.4, 2.6, z)", True), k=0.07), f(zz + "zz - face(y)", True), f("0.42 - y"), f("1.02 - z"), k=0.045)
top = meet(flank, f("z - shield(y) + 0.13*(abs(x)/0.85)^2.2", True), f("y - roof(z) + 0.045*(abs(x)/0.8)^2.2", True), f("1.02 - z"), f("1.0 - y"), k=0.085)
cab = m.field("cab", cached(relief(join(nose, top, k=0.05), swell), 0.03, (-1.15, 0.25, 0.85), (1.15, 2.3, 3.5)))
wheels = [rod((s * 0.62, R + 0.02, z), (s * 1.6, R + 0.02, z), 0.452) for z in AXLE for s in (1, -1)]
room = slab([(2.34, 0.67), (2.34, 1.17), (1.96, 1.86), (1.80, 1.975), (1.00, 2.03), (1.00, 0.67)], "side", -1.1, 1.1)
inner = [rod((s * 0.58, R + 0.02, AXLE[0]), (s * 1.6, R + 0.02, AXLE[0]), 0.485) for s in (1, -1)]
van = m.field("van", meet(carve(cab, wheels[:2], carve(meet(grow(cab, -0.045), room), inner)), f("1.14 - z")))

# --- The box
module = m.field("module", brick((0, (T + B) / 2, (Z0 + Z1) / 2), (W, (T - B) / 2, (Z1 - Z0) / 2), 0.045))
way = brick((0, FLOOR + 0.60, Z1), (0.31, 0.60, 0.3), 0.03)
box = m.field("box", carve(module, wheels[2:], brick((0, (T - 0.07 + FLOOR) / 2, (Z0 + Z1) / 2), (W - 0.06, (T - 0.07 - FLOOR) / 2, (Z1 - Z0) / 2 - 0.06)), way))

m.look("cabin", WHITE,
    layer("#6A5F50", "clamp((0.72 - y)*0.8*(0.6 + noise(3, 2)), 0, 0.4)"),
    layer("#101113", "y < 0.47"),
    layer("#45484D", "d < 0 - 0.030"),
    layer("#8E8A82", "(d < 0 - 0.030)*(y > 1.86)"),
    layer("#0D0E10", "(d < 0 - 0.012)*(hypot(z - 2.42, y - 0.415) < 0.47)*(z > 1.95)"),
    layer("#101113", "(d < 0 - 0.002)*(y > 1.262)*(d > 0 - 0.044)"), field="cab", rough=0.4)
m.look("module", WHITE,
    layer("#6A5F50", "clamp((0.80 - y)*0.8*(0.6 + noise(3, 2)), 0, 0.4)"),
    layer("#D4D8D8", "d < 0 - 0.05"),
    layer("#5F6E78", "(d < 0 - 0.05)*(ny > 0.7)*(y < 0.9)"),
    layer("#8B9196", "(d < 0 - 0.004)*(d > 0 - 0.055)"),
    layer("#0D0E10", "(d < 0 - 0.012)*(hypot(z + 1.95, y - 0.415) < 0.47)*(abs(x) > 0.6)"), field="module", rough=0.4)

# --- Doors of the cab
m.doors("Cab", (0.975, 1.0, 2.34), 62)
EDGE = [(1.33, 0.60), (1.90, 0.60), *arc((AXLE[0], R + 0.02), 0.52, 159, 115, 7), (2.29, 0.95), (2.30, 1.275), (1.875, 1.935), (1.80, 1.965), (1.33, 1.975)]
GLASS = [(1.41, 1.275), (2.20, 1.275), (1.835, 1.850), (1.41, 1.885)]
m.solid(carve(meet(van, slab(soft(grown(EDGE, -0.003), 0.03), "side", 0.45, 1.3)), grow(cab, -0.10), slab(soft(GLASS, 0.05), "side", 0.3, 1.4)), "cabin", 0.012, node="CabL", twin="CabR", mirror=True, material="paint.gloss", error=0.001, faces=3600)
m.decal(GLASS, "side", grow(cab, -0.014), "#D5DEDA", 0.05, 0.0, 0.15, node="CabGlassL", twin="CabGlassR", mirror=True, ao=0)
for s in "LR":
    m.pane("CabGlass" + s, "Cab" + s)
m.line(GLASS, "side", cab, RUBBER, 0.028, True, 0.05, 0.004, node="CabL", twin="CabR", mirror=True, material="plain.rubber")
m.rod((0.955, 1.27, 2.045), (0.875, 1.60, 2.000), 0.012, RUBBER, 8, node="CabL", twin="CabR", mirror=True)
SHIELD = [(-0.80, 1.305), (0.80, 1.305), (0.695, 1.915), (-0.695, 1.915)]
cuts = [carve(slab(soft(grown(EDGE, 0.003), 0.03), "side", s, s + 0.9), grow(cab, -0.10)) for s in (0.45, -1.35)] + [slab(soft(SHIELD, 0.10), "front", 1.72, 3.4)]
GRILLE = [(-0.47, 0.715), (0.47, 0.715), (0.50, 0.985), (-0.50, 0.985)]
LAMP = [(0.535, 0.735), (0.86, 0.735), (0.86, 0.975), (0.535, 0.975)]
grille = slab(soft(GRILLE, 0.03), "front", 3.0, 3.6)
lamps = both(slab(soft(LAMP, 0.02), "front", 2.95, 3.6))
m.solid(carve(van, cuts, carve(grille, grow(cab, -0.06)), carve(lamps, grow(cab, -0.03))), "cabin", 0.012, material="paint.gloss", error=0.001, faces=12000)
m.decal(SHIELD, "front", grow(cab, -0.014), "#D5DEDA", 0.10, 0.0, 0.12, node="Windshield", ao=0)
m.pane("Windshield")
m.line(SHIELD, "front", cab, RUBBER, 0.034, True, 0.10, 0.005, 0.03, material="plain.rubber")

# --- Nose
over = lambda region, a, b: meet(grow(cab, a), carve(region, grow(cab, b)))
m.look("mesh", "#070708")
m.solid(over(grille, -0.05, -0.075), "mesh", 0.014, error=0.002)
for k in range(5):
    m.line([(-0.47, 0.752 + k * 0.049), (0.47, 0.752 + k * 0.049)], "front", grow(cab, -0.016), "#33363A", 0.018, lift=0.0)
for x in (-0.16, 0.16):
    m.line([(x, 0.72), (x, 0.98)], "front", grow(cab, -0.022), "#33363A", 0.014, lift=0.0)
m.line(GRILLE, "front", cab, CHROME, 0.030, True, 0.03, 0.007, material="gunmetal.chrome")
m.look("lens", "#AEB8BF", layer("#D9720A", "(abs(x) > 0.775) | (y < 0.775)"))
m.solid(over(lamps, -0.004, -0.022), "lens", 0.009, material="gunmetal.chrome", error=0.001, faces=700, dice=0.03)
m.decal([arc((0.655, 0.880), 0.078, 0, 360, 24)[:-1]], "front", cab, "#8F979D", 0, 0.001, material="gunmetal.chrome", mirror=True)
m.decal([arc((0.655, 0.880), 0.058, 0, 360, 24)[:-1]], "front", cab, "#FFF4DA", 0, 0.003, material="resin.glow", ao=0, mirror=True)
m.line(LAMP, "front", cab, "#17181A", 0.016, True, 0.02, 0.004, 0.03, mirror=True)
m.line([(0.775, 0.74), (0.775, 0.97)], "front", cab, "#17181A", 0.010, lift=0.003, mirror=True)
bumper = meet(f("k = abs(x); z + 0.17*(k/0.9)^3 - 3.385", True), f("3.22 - z - 0.17*(abs(x)/0.9)^3", True), f("abs(y - 0.545) - 0.105"), f("abs(x) - 0.975"), k=0.03)
m.solid(bumper, CHROME, 0.016, material="gunmetal.chrome", error=0.001, faces=900, smooth=60)
m.box((0.62, 0.012, 0.09), "#17181A", (0, 0.656, 3.31), 0.004)
for x in (-0.62, 0.62):  # sirens over the bumper
    m.lathe([(0, 0.03), (0.35, 0.035), (0.8, 0.075), (1, 0.082), (0.94, 0.07), (0.5, 0.02), (0.5, 0)], (x, 0.545, 3.27), (x, 0.545, 3.375), "#1A1B1E", 22)
plate = mul(shift(0, 0.545, 3.392))
m.box((0.31, 0.155, 0.010), "#E9ECEE", m=plate, r=0.004)
m.text("EMS 53", 0.075, "#14306E", (0, -0.008), m=mul(plate, shift(0, 0, 0.0075)))
m.text("NEW YORK", 0.018, "#B0121A", (0, 0.055), m=mul(plate, shift(0, 0, 0.0075)))
m.line([(0.76, 2.56), (0.80, 2.9), (0.72, 3.12), (0.5, 3.20), (0, 3.235)], "top", cab, GAP, 0.008, mirror=True)
m.decal([(x, 2.545 - 0.13 * (abs(x) / 0.85) ** 2.2 + 0.0) for x in [-0.8 + 0.1 * k for k in range(17)]] + [(x, 2.62 - 0.13 * (abs(x) / 0.85) ** 2.2) for x in [0.8 - 0.1 * k for k in range(17)]], "top", cab, "#0C0C0D", 0, 0.004, 0.04)
for x in (-0.68, 0.02):
    m.line([(x, 1.325), (x + 0.30, 1.345), (x + 0.64, 1.350)], "front", cab, "#0A0A0B", 0.011, lift=0.010, step=0.05)
    m.line([(x, 1.27), (x + 0.12, 1.32), (x + 0.32, 1.346)], "front", cab, "#17181A", 0.013, lift=0.014, step=0.05)
# Mirrors, handles, steps
for y in (1.34, 1.60):
    m.tube([(0.90, y - 0.02, 2.06), (1.06, y, 2.16), (1.20, y + 0.01, 2.175)], 0.012, "#17181A", 8, node="CabL", twin="CabR", mirror=True)
m.solid(carve(brick((1.215, 1.475, 2.175), (0.105, 0.205, 0.048), 0.04), brick((1.215, 1.475, 2.10), (0.3, 0.3, 0.036))), "#17181A", 0.010, node="CabL", twin="CabR", mirror=True, faces=420, reach=2.4, error=0.001)
m.box((0.175, 0.255, 0.004), "#B9C2C8", (1.215, 1.525, 2.137), 0, node="CabL", twin="CabR", mirror=True, material="gunmetal.chrome")
m.box((0.165, 0.085, 0.004), "#B9C2C8", (1.215, 1.338, 2.137), 0, node="CabL", twin="CabR", mirror=True, material="gunmetal.chrome")
m.decal(rect(1.38, 1.120, 1.56, 1.180), "side", cab, GAP, 0.02, 0.003, node="CabL", twin="CabR", mirror=True)
m.box((0.024, 0.026, 0.15), CHROME, (1.004, 1.152, 1.47), 0.009, node="CabL", twin="CabR", mirror=True, material="gunmetal.chrome")
m.box((0.26, 0.05, 0.62), "#8E949A", (0.92, 0.47, 1.52), 0.015, material="gunmetal", mirror=True)
for k in range(6):
    m.box((0.22, 0.008, 0.02), "#3A3B3D", (0.92, 0.498, 1.27 + k * 0.10), mirror=True)

# --- The box: a door at its right, two behind and windows
m.door("Side", (-1.19, 1.5, 0.92), 95)
m.door("BackL", (1.02, 1.5, -3.49), 105)
m.door("BackR", (-1.02, 1.5, -3.49), -105)
SIDE = rect(0.16, FLOOR + 0.005, 0.92, 2.52)
BACK = rect(0.0, FLOOR + 0.005, 1.02, 2.48)
side_glass, back_glass, bench_glass = rect(0.30, 1.72, 0.78, 2.30), rect(0.18, 1.62, 0.84, 2.25), rect(-1.35, 1.75, -0.45, 2.25)
common = dict(material="paint.gloss", error=0.001)
m.solid(carve(meet(module, slab(soft(grown(SIDE, -0.004), 0.05), "side", -1.3, -1.145)), slab(soft(side_glass, 0.06), "side", -1.4, -1.0)), "module", 0.016, node="Side", faces=1500, reach=4, **common)
m.solid(carve(meet(module, slab(soft(grown(BACK, -0.004), 0.05), "front", -3.7, -3.445)), slab(soft(back_glass, 0.06), "front", -3.8, -3.2)), "module", 0.016, node="BackL", twin="BackR", mirror=True, faces=1500, reach=4, **common)
holes = [slab(soft(grown(SIDE, 0.004), 0.05), "side", -1.4, -1.1), slab(soft(rect(-1.024, FLOOR + 0.001, 1.024, 2.484), 0.05), "front", -3.8, -3.3), slab(soft(bench_glass, 0.06), "side", -1.4, -1.0)]
m.solid(carve(use("box"), holes), "module", 0.020, faces=7000, reach=4, ao=0.55, **common)
flat_glass = dict(ao=0)
m.decal(side_glass, "right", grow(module, -0.03), "#C9D6D2", 0.06, 0, 0.5, node="SideGlass", **flat_glass)
m.decal(back_glass, "back", grow(module, -0.03), "#C9D6D2", 0.06, 0, 0.5, node="BackGlassL", twin="BackGlassR", mirror=True, **flat_glass)
m.decal(bench_glass, "right", grow(module, -0.03), "#C9D6D2", 0.06, 0, 0.5, node="BenchGlass", **flat_glass)
m.pane("SideGlass", "Side")
m.pane("BackGlassL", "BackL")
m.pane("BackGlassR", "BackR")
m.pane("BenchGlass")
for o, view, kw in ((side_glass, "right", dict(node="Side")), (back_glass, "back", dict(node="BackL", twin="BackR", mirror=True)), (bench_glass, "right", {})):
    m.line(o, view, module, RUBBER, 0.036, True, 0.06, 0.006, material="plain.rubber", **kw)

# --- Paint over it: the band, the stripes and the letters
wheel_cut = 0.50


def band(y0, y1, color, lift=0.003):
    """Along both sides, in pieces that go with each door."""
    for view in ("side", "right"):
        spans = [("", Z0 + 0.045, Z1 - 0.045)] if view == "side" else [("", Z0 + 0.045, 0.150), ("Side", 0.170, 0.910), ("", 0.930, Z1 - 0.045)]
        for node, a, b in spans:
            m.decal(rect(a, y0, b, y1), view, module, color, 0, lift, 0.4, node=node, material="paint.gloss")


band(1.10, 1.38, RED)
band(1.405, 1.435, BLUE)
for node, a, b in (("", 1.17, 1.322), ("Cab", 1.338, 2.292), ("", 2.308, 2.80)):
    kw = dict(node=node and node + "L", twin=node and node + "R", mirror=True, material="paint.gloss")
    m.decal([(a, 0.955), (b, 0.955), (b, 1.105), (a, 1.105)], "side", cab, RED, 0, 0.0022, 0.05, **kw)
m.decal([(2.80, 0.955), (2.98, 1.03), (2.80, 1.105)], "side", cab, RED, 0, 0.0022, 0.05, mirror=True, material="paint.gloss")
# Chevrons behind, that point up to the middle
for x0, x1, y0, y1, node in ((0.012, 1.012, FLOOR + 0.02, 1.55, "Back"), (1.034, 1.150, 1.12, 2.52, "")):
    kw = dict(node=node and node + "L", twin=node and node + "R", mirror=True, material="paint.gloss")
    m.decal(rect(x0, y0, x1, y1), "back", module, RED, 0, 0.003, 0.5, **kw)
    for k in range(-3, 16):
        y = 0.60 + k * 0.30
        o = clipped([(0, y), (1.2, y - 0.9), (1.2, y - 0.75), (0, y + 0.15)], x0, y0, x1, y1)
        if len(o) > 2:
            m.decal(o, "back", module, YELLOW, 0, 0.0045, 0.5, **kw)


def star(view, at_, r, node="", twin="", mirror=False, on=module):
    kw = dict(node=node, twin=twin, mirror=mirror, material="paint.gloss")
    turned = lambda o, a: [(at_[0] + p[0] * math.cos(a) - p[1] * math.sin(a), at_[1] + p[0] * math.sin(a) + p[1] * math.cos(a)) for p in o]
    for color, w, h, lift in ((WHITE, 0.345, 1.045, 0.0045), (BLUE, 0.30, 1.0, 0.006)):
        for k in range(3):
            m.decal(turned(rect(-w * r / 2, -h * r / 2, w * r / 2, h * r / 2), math.radians(60 * k)), view, on, color, 0, lift + k * 0.0002, 0.04 if on != module else 0.5, **kw)
    m.line([(at_[0], at_[1] - 0.40 * r), (at_[0], at_[1] + 0.40 * r)], view, on, WHITE, 0.035 * r, lift=0.0078, step=0.05, **kw)
    m.line([(at_[0] + 0.10 * r * math.sin(t * 9) * (1 - 0.35 * t), at_[1] + (-0.30 + 0.62 * t) * r) for t in [k / 28 for k in range(29)]], view, on, WHITE, 0.030 * r, lift=0.0088, step=0.5, **kw)


star("side", (-1.15, 2.02), 0.66)
star("right", (-2.45, 2.02), 0.66)
star("back", (0.52, 1.24), 0.34, "BackL", "BackR", True)
for view in ("side", "right"):
    s = 1 if view == "side" else -1
    m.text("AMBULANCE", 0.205, WHITE, (-1.60, 1.24), view, module, 1.15, lift=0.0050, material="paint.gloss")
    m.text("EMERGENCY MEDICAL SERVICE", 0.085, BLUE, (-1.60, 1.535), view, module, 1.05, lift=0.004, material="paint.gloss")
    m.text("53", 0.26, RED, (0.55 if s > 0 else -0.12, 2.36), view, module, 1.1, lift=0.004, material="paint.gloss")
    m.text("DIAL 911", 0.12, BLUE, (-2.95 if s > 0 else -0.90, 2.40 if s > 0 else 2.40), view, module, 1.1, lift=0.004, material="paint.gloss")
m.text("AMBULANCE", 0.19, RED, (0, 2.615), "back", module, 1.15, lift=0.004, material="paint.gloss")
m.text("AMBULANCE", 0.21, RED, (0, 2.33), "front", module, 1.15, flip=True, lift=0.004, material="paint.gloss")
star("top", (0, 2.93), 0.36, on=cab)
m.text("FD", 0.085, BLUE, (1.75, 1.20), "side", cab, node="CabL", material="paint.gloss")
m.text("FD", 0.085, BLUE, (1.75, 1.20), "right", cab, node="CabR", material="paint.gloss")

# --- Details of the box
ALU = "#B9BEC2"
for x in (1, -1):
    for z in (Z0 + 0.012, Z1 - 0.012):
        m.box((0.05, T - B - 0.1, 0.05), ALU, (x * (W - 0.018), (T + B) / 2, z), 0.018, material="gunmetal")
    m.box((0.05, 0.05, Z1 - Z0 - 0.08), ALU, (x * (W - 0.012), T - 0.012, (Z0 + Z1) / 2), 0.02, material="gunmetal")
    for a, b in ((Z0 + 0.03, AXLE[1] - 0.50), (AXLE[1] + 0.50, Z1 - 0.03)):  # plates below
        if x > 0 or b < 0:
            m.box((0.012, 0.20, b - a), ALU, (x * (W + 0.004), B + 0.12, (a + b) / 2), 0.004, material="gunmetal")
m.box((0.012, 0.20, 1.60), ALU, (-(W + 0.004), B + 0.12, -0.65), 0.004, material="gunmetal")
m.line(arc((AXLE[1], R + 0.02), 0.475, 18, 162, 26), "side", module, ALU, 0.055, lift=0.016, step=0.2, material="gunmetal.chrome", mirror=True)
m.box((1.7, 0.24, 5.9), "#0E0F10", (0, 0.50, -0.2))
for x in (0.70, -0.70):
    m.box((0.06, 0.55, 1.05), GAP, (x * 0.86, 0.55, AXLE[1]))
for z0, z1, y0, y1 in ((0.16, 1.05, 0.80, 2.05), (-0.62, 0.08, 0.80, 1.08), (-3.38, -2.55, 0.80, 1.98)):
    m.line(rect(z0, y0, z1, y1), "side", module, GAP, 0.012, True, 0.03, 0.0062, 0.5)
    m.box((0.02, 0.11, 0.13), CHROME, (1.208, (y0 + y1) / 2 + 0.25, z0 + 0.13), 0.01, material="gunmetal.chrome")
    m.box((0.024, 0.06, 0.03), "#2A2C2E", (1.212, (y0 + y1) / 2 + 0.25, z0 + 0.13), 0.006)
m.box((1.90, 0.07, 0.34), "#77797B", (0, 0.50, -3.62), 0.012, material="gunmetal")
for k in range(18):
    m.box((0.018, 0.008, 0.30), "#3A3B3D", (-0.85 + k * 0.1, 0.538, -3.62), material="gunmetal")
m.box((0.36, 0.05, 0.80), "#77797B", (-1.18, 0.46, 0.54), 0.012, material="gunmetal")
for k in range(8):
    m.box((0.32, 0.008, 0.018), "#3A3B3D", (-1.18, 0.489, 0.19 + k * 0.1), material="gunmetal")
m.box((0.02, 0.22, 0.09), CHROME, (-1.215, 1.55, 0.25), 0.008, node="Side", material="gunmetal.chrome")
m.box((0.09, 0.22, 0.02), CHROME, (0.075, 1.70, -3.515), 0.008, node="BackL", twin="BackR", mirror=True, material="gunmetal.chrome")
m.tube([(0.10, 1.95, -3.50), (0.10, 1.95, -3.56), (0.10, 2.35, -3.56), (0.10, 2.35, -3.50)], 0.013, STEEL, 8, node="BackL", twin="BackR", mirror=True, material="gunmetal")
for y in (1.05, 1.65, 2.25):
    m.rod((1.03, y - 0.06, -3.505), (1.03, y + 0.06, -3.505), 0.013, STEEL, 10, mirror=True, material="gunmetal")
    m.rod((-1.205, y - 0.06, 0.93), (-1.205, y + 0.06, 0.93), 0.013, STEEL, 10, material="gunmetal")
for y, c, mat in ((0.66, "#D8DCDD", "resin.glass"), (0.80, "#B01010", "resin.glow"), (0.94, "#D9720A", "resin.glass")):
    m.lathe([(0, 0.066), (0.5, 0.064), (0.9, 0.045), (1, 0)], (1.11, y, -3.505), (1.11, y, -3.535), c, 20, mirror=True, material=mat, ao=0)
    m.lathe([(0, 0.076), (1, 0.074), (1, 0.064)], (1.11, y, -3.505), (1.11, y, -3.522), CHROME, 20, mirror=True, material="gunmetal.chrome")
# Lights with their bezels: they flash by turns
FLASH, CLEAR = "#FF1B14", "#FFF7E6"
for s, node in ((-1, "LightsA"), (1, "LightsB")):
    lights = [((0.26, 0.15, 0.05), (s * 0.96, 2.62, 1.185), 0), ((0.26, 0.15, 0.05), (s * 0.56, 2.62, 1.185), 0), ((0.22, 0.15, 0.05), (s * 1.02, 2.62, -3.525), 0)]
    lights += [((0.05, 0.15, 0.26), (s * 1.222, 2.62, z), 1) for z in (0.93, -3.26)]
    for size_, p, side in lights:
        m.box(size_, FLASH, p, 0.018, node=node, material="resin.glow", ao=0, segments=3)
        back_ = tuple(v + 0.035 if i != (0 if side else 2) else 0.03 for i, v in enumerate(size_))
        off = (-s * 0.013, 0, 0) if side else (0, 0, -0.013 if p[2] > 0 else 0.013)
        m.box(back_, CHROME, tuple(a + b for a, b in zip(p, off)), 0.01, material="gunmetal.chrome")
    m.box((0.05, 0.13, 0.28), CLEAR, (s * 1.222, 2.62, -1.2), 0.018, material="resin.glow", ao=0)
    for x in (0.18, 0.30):  # small ones in the grille
        m.box((0.10, 0.045, 0.03), FLASH, (s * x, 0.945, 3.262), 0.01, node=node, material="resin.glow", ao=0)
    m.plan("flash", node, 1.0, 0.011, 0.007, s * 0.8, 2.75, 1.4)
m.box((0.26, 0.13, 0.05), CLEAR, (0, 2.62, 1.185), 0.018, material="resin.glow", ao=0)

# --- Inside of the cab
for x in (0.46, -0.46):
    seat(m, (x, 0.67, 1.62), "#33363B", 0.52, 0.66)
m.look("dash", "#2B2D31", layer("#1B1C1F", "y > 1.15"), layer(tone="1 + noise(220, 1)*0.12"))
m.solid(join(slab([(2.38, 0.72), (2.40, 1.17), (2.22, 1.215), (2.06, 1.17), (2.03, 0.98), (2.16, 0.76)], "side", -0.88, 0.88, 0.03), brick((0.46, 1.19, 2.10), (0.22, 0.045, 0.07), 0.035), k=0.03), "dash", 0.018, faces=900, error=0.002, reach=2.6, smooth=50)
m.solid(brick((0, 0.86, 2.02), (0.19, 0.21, 0.28), 0.06), "#232428", 0.02, faces=260, error=0.002, reach=2.6, smooth=60)
gauges(m, mul(shift(0.46, 1.105, 2.020), rot("y", 180), rot("x", -12)))
steering(m, (0.46, 1.10, 1.88), -50, 0.20)
m.box((0.30, 0.17, 0.03), "#050506", (0, 1.09, 2.030), 0.01)
for k, c in enumerate(("#E01512", "#E8A010", "#38D060", "#E01512", "#58B8FF")):
    m.box((0.036, 0.026, 0.012), c, (-0.104 + k * 0.052, 1.125, 2.012), 0.004, material="resin.glow", ao=0)
m.box((0.21, 0.055, 0.010), "#12303A", (0, 1.07, 2.012), 0.003, material="resin.glow", ao=0)
m.box((1.74, 0.02, 1.2), "#141517", (0, 0.672, 1.75))
for z in (1.75,):
    m.solid(join(brick((0.895, 1.02, z), (0.035, 0.028, 0.24), 0.02), brick((0.925, 0.90, z), (0.014, 0.12, 0.34), 0.012), k=0.02), "#2B2D31", 0.012, faces=240, error=0.0015, node="CabL", twin="CabR", mirror=True, reach=2.4, smooth=60)

# --- Inside of the box: stretcher, bench, cabinets, chair
F = FLOOR + 0.012
CLEAN, PAD, STRAP, GOLD = "#E6E8E6", "#1D4A78", "#E0661A", "#E8B010"
m.look("vinyl", "#66747D", layer(tone="1 + noise(90, 2)*0.12"))
m.box((2.26, 0.012, 4.52), "vinyl", (0, FLOOR + 0.004, -1.17), material="plain.gloss", dice=0.15)
sx, sz = 0.02, -1.95
frame_ = []
for x in (-0.25, 0.25):
    m.tube([(sx + x, F + 0.44, sz - 0.95), (sx + x, F + 0.44, sz + 0.95)], 0.018, GOLD, 10, material="gunmetal")
    for z in (-0.62, 0.62):
        m.tube([(sx + x, F + 0.44, sz + z), (sx - x, F + 0.12, sz + z * 0.45)], 0.013, STEEL, 8, material="gunmetal")
        m.lathe([(0, 0.02), (0, 0.055), (0.15, 0.065), (0.85, 0.065), (1, 0.055), (1, 0.02)], (sx + x - 0.018, F + 0.065, sz + z * 1.1), (sx + x + 0.018, F + 0.065, sz + z * 1.1), "#101113", 18, material="plain.rubber")
        m.rod((sx + x, F + 0.065, sz + z * 1.1), (sx + x, F + 0.16, sz + z * 1.1), 0.012, STEEL, 8, material="gunmetal")
    m.tube([(sx + x, F + 0.15, sz - 0.72), (sx + x, F + 0.15, sz + 0.72)], 0.014, GOLD, 8, material="gunmetal")
    m.tube([(sx + x * 1.12, F + 0.52, sz - 0.35), (sx + x * 1.18, F + 0.74, sz - 0.30), (sx + x * 1.18, F + 0.74, sz + 0.20), (sx + x * 1.12, F + 0.52, sz + 0.25)], 0.012, STEEL, 8, material="gunmetal")
m.tube([(sx - 0.25, F + 0.44, sz - 0.95), (sx - 0.18, F + 0.44, sz - 1.03), (sx + 0.18, F + 0.44, sz - 1.03), (sx + 0.25, F + 0.44, sz - 0.95)], 0.018, GOLD, 10, material="gunmetal")
lift = mul(shift(sx, F + 0.51, sz + 0.32), rot("x", -32))
soft_ = dict(material="resin", smooth=60, reach=3.8, error=0.0015)
m.solid(relief(brick((sx, F + 0.51, sz - 0.31), (0.27, 0.05, 0.64), 0.045), "0 - 0.006*(line(z + 2.05, 0.012) | line(z + 2.50, 0.012))"), PAD, 0.014, faces=600, **soft_)
m.solid(moved(brick((0, 0, 0.34), (0.27, 0.05, 0.34), 0.045), lift), PAD, 0.014, faces=300, **soft_)
m.solid(moved(relief(ball((0, 0.10, 0.49), (0.21, 0.065, 0.15)), "0.010*noise(9, 2)"), lift), "#F0F1EE", 0.012, faces=420, **{**soft_, "material": "cloth"})
m.solid(relief(brick((sx, F + 0.560, sz - 0.50), (0.285, 0.022, 0.40), 0.02), "0.012*noise(7, 2) + 0.006*line(z + 2.20, 0.02)"), "#C4CFD8", 0.013, faces=700, **{**soft_, "material": "cloth"})
for z in (-0.72, -0.10, 0.18):
    m.box((0.585, 0.012, 0.05), STRAP, (sx, F + (0.593 if z < 0 else 0.566), sz + z), 0.004, material="cloth")
    m.box((0.07, 0.018, 0.065), STEEL, (sx + 0.05, F + (0.597 if z < 0 else 0.570), sz + z), 0.005, material="gunmetal")
# Bench at the right, with its back
m.box((0.52, 0.40, 2.35), "#D8DBDA", (-0.84, F + 0.20, -2.15), 0.01)
for k in range(3):
    m.box((0.012, 0.32, 0.74), "#C9CDCC", (-0.576, F + 0.20, -2.93 + k * 0.78), 0.005)
    m.box((0.02, 0.03, 0.14), STEEL, (-0.566, F + 0.30, -2.93 + k * 0.78), 0.006, material="gunmetal")
m.solid(relief(join(brick((-0.84, F + 0.445, -2.15), (0.275, 0.048, 1.17), 0.04), brick((-1.085, F + 0.80, -2.15), (0.040, 0.17, 1.17), 0.035)), "0 - 0.008*(every(z + 2.15 + 0.39, 0.78) < 0.008)"), PAD, 0.018, faces=1100, **soft_)
for z in (-3.0, -2.2, -1.4):
    m.box((0.56, 0.010, 0.05), STRAP, (-0.84, F + 0.496, z), 0.003, material="cloth")
# Cabinets at the left
m.box((0.46, 0.86, 3.50), CLEAN, (0.87, F + 0.43, -1.62), 0.01)
m.box((0.50, 0.03, 3.54), "#3C566B", (0.86, F + 0.875, -1.62), 0.008, material="plain.gloss")
for k in range(5):
    z = -3.02 + k * 0.70
    for y, h in ((F + 0.24, 0.42), (F + 0.66, 0.34)):
        m.box((0.014, h, 0.66), "#DDE0DF", (0.636, y, z), 0.005)
        m.box((0.02, 0.022, 0.14), STEEL, (0.626, y + h / 2 - 0.05, z), 0.006, material="gunmetal")
for y in (1.78, 1.33):
    m.box((0.36, 0.03, 3.50), CLEAN, (0.92, F + y, -1.62))
for k in range(6):
    m.box((0.36, 0.45, 0.03), CLEAN, (0.92, F + 1.555, -3.36 + k * 0.695))
import random

rand = random.Random(5)
COLORS = ["#2A6FB0", "#E8E8E4", "#C23A28", "#3F8E5A", "#E0A020", "#B8C4CA"]
for k in range(5):  # what the cabinets hold
    z = -3.30 + k * 0.695
    while z < -3.30 + k * 0.695 + 0.52:
        w, h, c = rand.uniform(0.06, 0.16), rand.uniform(0.10, 0.30), rand.choice(COLORS)
        if rand.random() < 0.35:
            m.lathe([(0, 0), (0, 0.035), (0.72, 0.035), (0.85, 0.014), (1, 0.014), (1, 0)], (0.86, F + 1.345, z + w / 2), (0.86, F + 1.345 + h, z + w / 2), c, 12, material="resin")
        else:
            m.box((0.20, h, w), c, (0.95, F + 1.345 + h / 2, z + w / 2), 0.006)
            m.box((0.002, h * 0.35, w * 0.7), "#F4F4F0", (0.849, F + 1.345 + h * 0.6, z + w / 2))
        z += w + 0.02
    a = -3.345 + k * 0.695
    m.prism(rect(a, F + 1.36, a + 0.665, F + 1.75), "side", 0.733, 0.737, "#D0DCDC", node=f"Cabinet{k}", ao=0)
    m.pane(f"Cabinet{k}")
# Monitor, oxygen, gloves, rails and a chair
m.box((0.20, 0.24, 0.32), "#C8B018", (0.86, F + 1.02, -1.25), 0.03, segments=3)
m.box((0.006, 0.15, 0.21), "#04140C", (0.758, F + 1.05, -1.25), material="resin.glass")
beat = [(-1.35, 0), (-1.30, 0), (-1.285, 0.012), (-1.27, 0), (-1.262, -0.012), (-1.252, 0.055), (-1.242, -0.03), (-1.232, 0), (-1.20, 0.014), (-1.18, 0), (-1.15, 0)]
m.tube([(0.752, F + 1.065 + y, z) for z, y in beat], 0.0026, "#40FF80", 4, 1, material="resin.glow", ao=0)
m.tube([(0.752, F + 1.005 + 0.012 * math.sin(k * 0.9), -1.35 + k * 0.01) for k in range(21)], 0.0022, "#40C8FF", 4, 1, material="resin.glow", ao=0)
for x, c in ((0.80, "#2E8B4A"), (0.98, "#2E8B4A")):
    m.lathe([(0, 0), (0, 0.065), (0.04, 0.075), (0.72, 0.075), (0.84, 0.03), (0.90, 0.03), (0.90, 0.045), (1, 0.045), (1, 0)], (x, F + 0.89, -0.02), (x, F + 1.50, -0.02), c, 20, material="paint.gloss")
for k, c in enumerate(("#3A7FC4", "#8E5AB0", "#3A7FC4")):
    m.box((0.08, 0.13, 0.24), c, (0.99, F + 1.20 - 0.02, -0.75 - k * 0.27 + 0.2), 0.008)
for x in (-0.35, 0.35):
    m.tube([(x, 2.70, 0.4), (x, 2.60, 0.35), (x, 2.60, -3.0), (x, 2.70, -3.05)], 0.014, STEEL, 10, material="gunmetal")
m.tube([(-0.35, 2.60, -1.2), (-0.35, 2.50, -1.2)], 0.004, STEEL, 6)
m.solid(ball((-0.35, 2.40, -1.2), (0.055, 0.11, 0.022)), "#DDE8EC", 0.010, faces=200, material="resin", reach=3)
m.tube([(-0.35, 2.29, -1.2), (-0.32, 2.05, -1.3), (-0.20, 1.72, -1.5), (-0.16, F + 0.62, -1.75)], 0.0035, "#DDE8EC", 5, 6)
for z in (-2.6, -1.3, 0.0):
    m.box((0.30, 0.03, 0.75), "#FFFFFF", (0, 2.70, z), 0.01, material="resin.glow", ao=0)
seat(m, (0.0, F, 0.45), PAD, 0.48, 0.62, -8, material="resin", turn=180)
m.plan("lamp", 1.0, 0.98, 0.94, 0.0, 2.45, -1.3, 5.5)

# --- Wheels: white steel with holes, and two tires on each side behind
wheel_look(m)
m.look("rim", "#C9CED1", layer("#6A5F50", "clamp(noise(12, 2)*0.4, 0, 0.3)"))


def tire(at_, wide, node):
    h = wide / 2
    tread = "a = atan2(z, y); s = abs(x - %.3f); 0 - 0.008*(hypot(y, z) > 0.376)*((abs(s - 0.024) < 0.005) | ((every(a*0.395 + s*0.35, 0.0620) < 0.0055) & (s > 0.034)))" % at_
    sec = f("q = abs(x - %.3f) - %.3f; w = abs(hypot(y, z) - 0.3175) - 0.0325; hypot(max(q, 0), max(w, 0)) + min(max(q, w), 0) - 0.045" % (at_, h - 0.045))
    m.solid(relief(sec, tread), "tire", 0.0075, faces=4600, error=0.0012, material="plain.rubber", reach=0.5, smooth=35, node=node)


def rim(profile, node):
    m.lathe([(0.5 + d, r) for d, r in profile], (-0.5, 0, 0), (0.5, 0, 0), "rim", 64, material="paint.gloss", smooth=50, node=node)


tire(0, 0.235, "Wheel")
rim([(0.100, 0.260), (0.108, 0.252), (0.100, 0.243), (0.070, 0.236), (0.050, 0.222), (0.060, 0.200), (0.078, 0.160), (0.082, 0.100), (0.082, 0)], "Wheel")
m.lathe([(0, 0.072), (0.5, 0.070), (0.55, 0.050), (0.9, 0.046), (1, 0.03), (1, 0)], (0.08, 0, 0), (0.155, 0, 0), CHROME, 26, material="gunmetal.chrome", node="Wheel")
tire(0, 0.225, "Twin")
tire(-0.265, 0.225, "Twin")
rim([(0.098, 0.260), (0.106, 0.252), (0.098, 0.243), (0.040, 0.238), (-0.040, 0.225), (-0.055, 0.200), (-0.050, 0.150), (-0.040, 0.110), (-0.040, 0)], "Twin")
m.lathe([(0, 0.092), (0.6, 0.088), (0.65, 0.060), (0.95, 0.056), (1, 0.04), (1, 0)], (-0.04, 0, 0), (0.085, 0, 0), CHROME, 26, material="gunmetal.chrome", node="Twin")
for node, x in (("Wheel", 0.082), ("Twin", -0.040)):
    m.rod((x - 0.10 if node == "Wheel" else -0.38, 0, 0), (x - 0.06 if node == "Wheel" else -0.33, 0, 0), 0.25, "#17181A", 24, node=node)
    for k in range(8):
        a = math.radians(45 * k)
        hand = lambda r: (0.071 + (0.180 - r) * 0.1 if node == "Wheel" else -0.0505, r * math.cos(a), r * math.sin(a))
        m.lathe([(0, 0.027), (0.5, 0.027), (1, 0.021), (1, 0)], tuple(hand(0.182)), (hand(0.182)[0] + 0.006, *hand(0.182)[1:]), "#050506", 14, node=node, ao=0)
        a = math.radians(45 * k + 22)
        m.lathe([(0, 0.013), (1, 0.013), (1, 0)], (x, 0.118 * math.cos(a), 0.118 * math.sin(a)), (x + 0.028, 0.118 * math.cos(a), 0.118 * math.sin(a)), CHROME, 6, material="gunmetal.chrome", node=node)
for s in (1, -1):
    m.plan("wheel", "Wheel", s * 0.84, R, AXLE[0])
    m.plan("wheel", "Twin", s * 1.04, R, AXLE[1])

m.stop("-", (-0.95, 0.3, 2.36), (0.95, 1.20, 3.36))
m.stop("-", (-0.97, 0.3, 1.16), (0.97, 0.67, 2.36))
m.stop("-", (-0.80, 2.02, 1.16), (0.80, 2.10, 1.9))
m.stop("-", (0.62, 0.3, Z0), (W, T, Z1))
m.stop("-", (-W, 0.3, Z0), (W, FLOOR, Z1))
m.stop("-", (-W, 2.70, Z0), (W, T, Z1))
m.stop("-", (-W, FLOOR, Z0), (-0.60, 1.35, -0.97))
m.stop("-", (-W, FLOOR, -0.97), (-1.12, 1.73, 0.16))
m.stop("-", (-W, 2.27, Z0), (-1.12, T, 0.92))
m.stop("-", (-W, FLOOR, 0.92), (-0.31, T, Z1))
m.stop("-", (0.31, FLOOR, Z1 - 0.1), (0.62, T, Z1))
m.stop("Side", (-1.22, FLOOR, 0.16), (-1.12, 2.52, 0.92))
m.stop("CabL", (0.88, 0.60, 1.34), (1.0, 1.26, 2.30))
m.stop("CabR", (-1.0, 0.60, 1.34), (-0.88, 1.26, 2.30))
m.stop("BackL", (0.0, FLOOR, -3.52), (1.02, 2.48, -3.42))
m.stop("BackR", (-1.02, FLOOR, -3.52), (0.0, 2.48, -3.42))
m.plan("floor", -0.95, -3.80, 0.95, Z0, 0.44, 0.44, "z")
m.plan("floor", -1.14, Z0, 0.62, Z1, FLOOR + 0.01, FLOOR + 0.01, "z")
m.plan("floor", -1.45, 0.16, -1.14, 0.92, 0.44, 0.44, "z")
m.save("ambulance")
