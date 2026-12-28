"""Yellow cab of New York, traced over a photograph of its side: 5.39 x 1.98 m, 2.91 m between axles.
The body is one distance field; the doors, the holes, the lamps and the moldings are cut from it."""

from studio import *

m = Model("StudioTaxi", "kit")
AXLES, TRACK, TIRE = (1.70, -1.21), 0.80, 0.345
NOSE, TAIL = 2.76, -2.63
YELLOW, GAP = "#F2A20A", "#050506"

# --- The body
m.curve("half", (TAIL, 0.845), (-2.5, 0.900), (-2.1, 0.950), (-1.2, 0.982), (0, 0.985), (1.2, 0.982), (1.9, 0.955), (2.4, 0.905), (NOSE, 0.84))
m.curve("top", (TAIL, 0.915), (-2.58, 0.955), (-2.45, 0.985), (-2.0, 1.005), (-1.4, 1.005), (0.0, 0.995), (0.9, 0.988), (1.25, 0.972), (1.7, 0.915), (2.2, 0.825), (2.55, 0.745), (NOSE, 0.68))
m.curve("low", (TAIL, 0.36), (-2.4, 0.31), (-1.6, 0.255), (0, 0.235), (1.6, 0.235), (2.3, 0.225), (NOSE, 0.25))
m.curve("side", (0, 0.930), (0.06, 0.958), (0.2, 0.984), (0.42, 1.0), (0.62, 1.0), (0.75, 0.991), (0.87, 0.965), (0.95, 0.930), (1.0, 0.890))
m.curve("crown", (TAIL, 0.020), (-1.8, 0.035), (0, 0.030), (1.4, 0.050), (2.3, 0.040), (NOSE, 0.020))
# From above, the nose and the tail are round
zz = "k = abs(x); zz = z + if(z > 1.9, 0.21*(k/0.9)^3.2*((z - 1.9)/0.86)^1.3, 0) - if(z < 0 - 2, 0.13*(k/0.9)^3.4*((0 - 2 - z)/0.63)^1.3, 0);"
flank = f(zz + "b = low(zz); k - half(zz)*side(clamp((y - b)/(top(zz) - b), 0, 1))", True)
lid = f(zz + "y - top(zz) + crown(zz)*(k/0.9)^2.2", True)
ends = f(zz + "max(zz - %.3f - 0.030*step(0.52, 0.47, y), %.3f - zz - 0.028*step(0.66, 0.60, y))" % (NOSE - 0.02, TAIL + 0.02), True)
floor = f(zz + "low(zz) - y", True)
lower = meet(meet(flank, lid, k=0.085), ends, floor, k=0.07)
# The cabin
m.curve("cabin", (0.85, 0.860), (1.0, 0.822), (1.2, 0.742), (1.36, 0.660), (1.46, 0.590))
m.curve("shield", (0.85, 1.42), (0.97, 1.20), (1.10, 0.97), (1.25, 0.70), (1.36, 0.49), (1.46, 0.27))
m.curve("rear", (0.85, -1.90), (1.0, -1.66), (1.15, -1.42), (1.30, -1.17), (1.40, -0.97), (1.46, -0.82))
m.curve("roof", (-1.3, 0.085), (-1.0, 0.030), (-0.6, 0.006), (-0.2, 0.0), (0.2, 0.012), (0.5, 0.045), (0.8, 0.11))
upper = meet(
    f("abs(x) - cabin(y)", True),
    f("z - shield(y) + 0.12*(x/0.75)^2 - 0.0", True),
    f("rear(y) + 0.10*(x/0.72)^2 - z", True),
    f("y - 1.452 + 0.040*(x/0.6)^2 + roof(z)", True),
    k=0.075,
)
upper["of"][1]["expr"] = "z - shield(y) + 0.12*(abs(x)/0.75)^2.2"
upper["of"][2]["expr"] = "rear(y) + 0.10*(abs(x)/0.72)^2.4 - z"
upper["of"][3]["expr"] = "y - 1.452 + 0.040*(abs(x)/0.6)^2 + roof(z)"
cab = m.field("cab", cached(upper, 0.03, (-1.12, 0.12, -2.8), (1.12, 1.62, 2.95)))
ARCH = 0.405
swell = "z1 = hypot(z - %.2f, y - %.3f); z2 = hypot(z + %.2f, y - %.3f); r = min(z1, z2); 0.013*step(0.475, 0.415, r)*(abs(x) > 0.6)" % (AXLES[0], TIRE + 0.01, -AXLES[1], TIRE + 0.01)
skin = m.field("skin", cached(relief(join(lower, meet(cab, f("0.86 - y")), k=0.045), swell), 0.03, (-1.12, 0.12, -2.8), (1.12, 1.62, 2.95)))
wells = [rod((s * 0.54, TIRE + 0.01, z), (s * 1.4, TIRE + 0.01, z), ARCH) for z in AXLES for s in (1, -1)]
m.field("car", carve(skin, *wells))

room = slab([(1.06, 0.34), (1.12, 0.90), (1.02, 1.05), (0.42, 1.47), (-1.05, 1.47), (-1.55, 1.10), (-1.16, 0.95), (-1.13, 0.64), (-0.72, 0.52), (-0.68, 0.34)], "side", -1.2, 1.2)
hollow = meet(grow(skin, -0.042), room)
wells_in = [rod((s * 0.50, TIRE + 0.01, AXLES[1]), (s * 1.4, TIRE + 0.01, AXLES[1]), ARCH + 0.03) for s in (1, -1)]
# The pillars of the windshield are not hollow
pillars = both(thread([(0.79, 0.98, 0.98), (0.735, 1.10, 0.80), (0.665, 1.25, 0.545), (0.600, 1.38, 0.30)], 0.055))
m.field("hull", carve(use("car"), carve(hollow, pillars, *wells_in)))

# --- Doors and windows: outlines seen from the side
arch = arc((AXLES[1], TIRE + 0.01), 0.455, 18, 70, 9)
SIDE0 = [(1.00, 0.335), (1.040, 0.60), (1.02, 0.90), (0.940, 1.000), (0.860, 1.035), (0.270, 1.366), (0.200, 1.386), (-0.010, 1.386), (-0.010, 0.335)]
SIDE1 = [(-0.022, 0.335), (-0.022, 1.386), (-0.800, 1.386), (-0.905, 1.350), (-1.085, 1.150), (-1.105, 1.015), (-1.055, 0.94), *arch[::-1], (-0.735, 0.335)]
FRONT = [(0.780, 1.030), (0.045, 1.030), (0.045, 1.345), (0.195, 1.345), (0.280, 1.315)]
BACK = [(-0.075, 1.030), (-1.030, 1.040), (-1.030, 1.130), (-0.860, 1.345), (-0.790, 1.345), (-0.075, 1.345)]
fw = [(-0.700, 1.020), (0.700, 1.020), (0.545, 1.392), (-0.545, 1.392)]
bw = [(-0.690, 1.055), (0.690, 1.055), (0.545, 1.365), (-0.545, 1.365)]


m.look("body", YELLOW,
    layer("#111214", "y < 0.285"),
    layer("#6A5A45", "clamp((0.55 - y)*0.8*(0.6 + noise(4, 2)), 0, 0.45)"),
    layer("#34353A", "inn"),
    layer("#8A867C", "inn*(y > 1.33)"),
    layer("#0B0C0D", "(inn*(y < 0.42)) | well"),
    layer("#101113", "(d < 0 - 0.002)*(y > 1.028)*(abs(x) > 0.45) | (d < 0 - 0.006)*(y > 1.0)"),
    lets="well = (min(hypot(z - 1.70, y - 0.355), hypot(z + 1.21, y - 0.355)) < 0.425)*(d < 0 - 0.012); inn = d < 0 - 0.030",
    field="skin")

m.doors("Front", (0.950, 0.66, 1.02), 62)
m.doors("Back", (0.955, 0.66, -0.016), 60)
hull = use("hull")
holes = []
for part, edge, window in (("Front", SIDE0, FRONT), ("Back", SIDE1, BACK)):
    leaf = meet(hull, slab(soft(grown(edge, -0.003), 0.03), "side", 0.45, 1.3))
    glass = slab(soft(window), "side", 0.3, 1.4)
    m.solid(carve(leaf, grow(skin, -0.075), glass), "body", 0.0115, node=part + "L", twin=part + "R", mirror=True, material="paint.gloss", error=0.0008, faces=4200)
    m.decal(window, "side", grow(cab, -0.014), "#D5DEDA", 0.045, 0.0, 0.12, node=part + "GlassL", twin=part + "GlassR", mirror=True, ao=0)
    m.pane(part + "GlassL", part + "L")
    m.pane(part + "GlassR", part + "R")
    m.line(window, "side", cab, RUBBER, 0.024, True, 0.045, 0.0045, node=part + "L", twin=part + "R", mirror=True, material="plain.rubber")
    holes += [carve(slab(soft(grown(edge, 0.003), 0.03), "side", s, s + 0.9), grow(skin, -0.075)) for s in (0.45, -1.35)]
holes += [slab(soft(fw, 0.08), "front", 0.1, 1.6), slab(soft(bw, 0.08), "front", -2.2, -0.9)]
# Beds of the lamps, the grille and the plate
LAMP = [(0.440, 0.565), (1.05, 0.585), (1.05, 0.725), (0.455, 0.728)]
TAILS = [(0.440, 0.735), (1.05, 0.735), (1.05, 0.930), (0.440, 0.930)]
GRILLE = [(-0.375, 0.555), (0.375, 0.555), (0.405, 0.640), (0.385, 0.722), (-0.385, 0.722), (-0.405, 0.640)]
front_lamp = both(meet(slab(soft(LAMP, 0.03), "front", 2.18, 3.2), f("2.250 + (0.73 - y)*0.45 - z")))
rear_lamp = both(meet(slab(soft(TAILS, 0.03), "front", -3.2, -2.36), f("z + 2.42 + (0.93 - y)*0.2")))
deep = [meet(front_lamp, f("0 - 1")), meet(rear_lamp, f("0 - 1"))]
grille = slab(soft(GRILLE, 0.04), "front", 2.5, 3.2)
beds = [carve(meet(g, f("%s" % z)), grow(skin, -d)) for g, z, d in ((grille, "2.4 - z", 0.05), (front_lamp, "2.1 - z", 0.035), (rear_lamp, "z + 2.3", 0.02))]
m.solid(carve(hull, *holes, *beds), "body", 0.0105, material="paint.gloss", error=0.0011, faces=19000)

m.decal(fw, "front", grow(cab, -0.012), "#D5DEDA", 0.08, 0.0, 0.12, node="Windshield", ao=0)
m.decal(bw, "back", grow(cab, -0.012), "#D5DEDA", 0.08, 0.0, 0.12, node="RearGlass", ao=0)
m.pane("Windshield")
m.pane("RearGlass")
m.line(fw, "front", cab, RUBBER, 0.034, True, 0.08, 0.005, 0.02, material="plain.rubber")
m.line(bw, "back", cab, RUBBER, 0.030, True, 0.08, 0.005, 0.02, material="plain.rubber")

# --- Lamps: lenses that follow the body, over their mirrors
over = lambda region, a, b: meet(grow(skin, a), carve(region, grow(skin, b)))
m.look("lens", "#C4CDD4", layer("#D9720A", "abs(x) > 0.735"))
m.solid(over(meet(front_lamp, f("0.0 - y")), -0.008, -0.022), "lens", 0.0065, material="gunmetal.chrome", error=0.0012, faces=1100, dice=0.03)
for x, r in ((0.545, 0.050), (0.660, 0.046)):
    m.decal([arc((x, 0.650), r, 0, 360, 24)[:-1]], "front", grow(skin, -0.008), "#8F979D", 0, 0.002, material="gunmetal.chrome", mirror=True)
    m.decal([arc((x, 0.650), r * 0.72, 0, 360, 24)[:-1]], "front", grow(skin, -0.008), "#FFF6DC", 0, 0.004, material="resin.glow", ao=0, mirror=True)
m.look("tail", "#8E0B0E", layer("#D8DCDE", "(abs(x) < 0.56) & (y < 0.80)"))
m.solid(over(rear_lamp, 0.003, -0.016), "tail", 0.0065, material="resin.glass", error=0.0012, faces=1300, dice=0.03)
m.line([(0.445, 0.835), (0.80, 0.835)], "back", grow(skin, 0.003), "#2A0506", 0.007, mirror=True)
m.decal(rect(0.58, 0.85, 0.76, 0.905), "back", grow(skin, 0.003), "#E01512", 0.012, 0.002, material="resin.glow", ao=0, mirror=True)
m.look("mesh", "#08080A", layer("#17181A", "(every(x, 0.030) < 0.003) | (every(y - 0.012*(fract(x/0.06) > 0.5), 0.024) < 0.0025)"))
m.solid(over(grille, -0.036, -0.055), "mesh", 0.010, error=0.0015)
for k in range(5):
    y = 0.578 + k * 0.030
    m.line([(-0.385, y), (0.385, y)], "front", grow(skin, -0.022), "#1C1D20", 0.010, lift=0.0, step=0.1)
for k in range(-6, 7):
    m.line([(k * 0.058, 0.56), (k * 0.058, 0.718)], "front", grow(skin, -0.024), "#1C1D20", 0.006, lift=0.0, step=0.1)
m.line(GRILLE, "front", skin, CHROME, 0.022, True, 0.04, 0.005, 0.04, material="gunmetal.chrome")
m.text("CAB", 0.030, CHROME, (0, 0.640), "front", grow(skin, -0.016), material="gunmetal.chrome")

# --- Moldings, handles and gaps
strip = lambda y0, y1, z0, z1: meet(slab(rect(z0, y0, z1, y1), "side", 0.5, 1.4))
m.look("trim", "#17181A")
for part, z0, z1 in (("Front", 0.0, 1.02), ("Back", -0.74, -0.034)):
    m.solid(over(slab(rect(z0, 0.500, z1, 0.548), "side", 0.5, 1.4), 0.011, -0.002), "trim", 0.008, node=part + "L", twin=part + "R", mirror=True, material="plain.rubber", error=0.0012, faces=260)
for z0, z1 in ((1.03, 1.268), (2.135, 2.42), (-2.30, -1.65)):
    m.solid(over(slab(rect(z0, 0.500, z1, 0.548), "side", 0.5, 1.4), 0.011, -0.002), "trim", 0.008, mirror=True, material="plain.rubber", error=0.0012, faces=200)
m.solid(over(slab(rect(-0.86, 0.425, 0.86, 0.462), "front", 2.3, 3.2), 0.008, -0.002), "trim", 0.008, material="plain.rubber", error=0.0012, faces=260)
m.solid(over(slab(rect(-0.86, 0.540, 0.86, 0.580), "front", -3.2, -2.3), 0.008, -0.002), "trim", 0.008, material="plain.rubber", error=0.0012, faces=260)
m.decal(rect(-0.50, 0.285, 0.50, 0.375), "front", skin, "#070708", 0.03, 0.003)
for x in (0.62,):
    m.decal(rect(x - 0.07, 0.305, x + 0.07, 0.365), "front", skin, "#C4CDD4", 0.02, 0.004, material="gunmetal.chrome", mirror=True)
m.line([(0.66, 1.16), (0.71, 1.55), (0.70, 2.1), (0.63, 2.52), (0.46, 2.63), (0, 2.665)], "top", skin, GAP, 0.007, mirror=True)
m.line([(0.66, -1.66), (0.70, -2.05), (0.69, -2.40), (0.66, -2.52), (0, -2.545)], "top", skin, GAP, 0.007, mirror=True)
m.line(rect(-2.16, 0.62, -2.00, 0.78), "side", skin, GAP, 0.006, True, 0.025, step=0.02)
for part, z in (("Front", 0.115), ("Back", -0.86)):
    m.decal(rect(z - 0.095, 0.838, z + 0.095, 0.892), "side", skin, GAP, 0.02, 0.0025, node=part + "L", twin=part + "R", mirror=True)
    m.solid(join(brick((0.989, 0.868, z), (0.010, 0.013, 0.078), 0.009), both(brick((0.0, 0, 0), (0.001, 0.001, 0.001)))), YELLOW, 0.006, node=part + "L", twin=part + "R", mirror=True, faces=160, error=0.001, reach=1.2, material="paint.gloss")
    m.rod((0.977, 0.850, z - 0.075), (0.984, 0.850, z - 0.075), 0.009, CHROME, 10, node=part + "L", twin=part + "R", mirror=True, material="gunmetal.chrome")
# Mirrors go with the doors
arm = join(limb((0.80, 1.045, 0.80), (0.90, 1.055, 0.815), 0.020), brick((0.985, 1.085, 0.810), (0.105, 0.066, 0.050), 0.042), k=0.03)
m.solid(carve(arm, brick((1.0, 1.085, 0.750), (0.2, 0.2, 0.026))), YELLOW, 0.008, node="FrontL", twin="FrontR", mirror=True, faces=520, error=0.0015, reach=1.4, material="paint.gloss")
m.solid(brick((0.985, 1.085, 0.7765), (0.092, 0.054, 0.0025)), "#B9C2C8", 0.006, node="FrontL", twin="FrontR", mirror=True, faces=140, error=0.001, reach=1.4, material="gunmetal.chrome")
base = lambda x: 1.215 - 0.12 * (abs(x) / 0.75) ** 2.2
xs = [-0.68 + 0.085 * k for k in range(17)]
m.decal([(x, base(x) - 0.02) for x in xs] + [(x, base(x) + 0.075) for x in xs[::-1]], "top", skin, "#0C0C0D", 0, 0.004, 0.03)
for x in (-0.62, 0.0):
    m.line([(x, 1.035), (x + 0.30, 1.065), (x + 0.58, 1.075)], "front", cab, "#0A0A0B", 0.009, lift=0.008, step=0.04)
    m.line([(x, 1.000), (x + 0.10, 1.040), (x + 0.30, 1.066)], "front", cab, "#17181A", 0.012, lift=0.012, step=0.04)
m.rod((0.52, 0.275, -2.30), (0.52, 0.262, -2.60), 0.028, "#6A6D70", 14, material="gunmetal")
m.box((1.5, 0.05, 3.0), "#0B0C0D", (0, 0.235, 0.15), 0.02)
m.solid(meet(join(*[slab(rect(z - 0.46, 0.24, z + 0.46, 0.80), "side", 0.52, 0.56) for z in AXLES]), grow(skin, -0.05)), GAP, 0.03, mirror=True, error=0.004)


def plate(z, y, turn, number):
    here = mul(shift(0, y, z), rot("y", turn))
    m.box((0.31, 0.155, 0.010), "#E8A21A", m=here, r=0.004)
    m.line([rect(-0.148, -0.070, 0.148, 0.070)], "front", brick((0, 0, 0), (0.2, 0.2, 0.005)), "#14306E", 0.005, True, 0.012, 0.002, matrix=flat(here), eye=0.5)
    m.text(number, 0.078, "#14244E", (0, -0.006), m=mul(here, shift(0, 0, 0.0075)))
    m.text("NEW YORK", 0.018, "#14244E", (0, 0.055), m=mul(here, shift(0, 0, 0.0075)))
    m.text("TAXI", 0.016, "#14244E", (0, -0.058), m=mul(here, shift(0, 0, 0.0075)))


plate(NOSE + 0.030, 0.395, 0, "7N46T")
plate(TAIL - 0.012, 0.790, 180, "7N46T")

# --- Letters: the T inside of its circle, as in the photograph
BLACK = "#0A0A0B"
for s, view in ((1, "side"), (-1, "right")):
    door = "L" if s > 0 else "R"
    m.decal([arc((0.52, 0.735), 0.108, 0, 360, 36)[:-1]], view, skin, BLACK, 0, 0.003, 0.05, node="Front" + door, material="paint.gloss")
    m.text("T", 0.128, YELLOW, (0.52, 0.735), view, skin, 1.15, lift=0.0055, node="Front" + door, material="paint.gloss")
    for words, dz in (("NYC", 0.245), ("AXI", -0.255)):
        m.text(words, 0.108, BLACK, (0.52 + dz * s, 0.735), view, skin, 1.05, lift=0.003, node="Front" + door, material="paint.gloss")
    m.decal([rect(-0.60, 0.665, -0.17, 0.800)], view, skin, BLACK, 0.012, 0.003, node="Back" + door, material="paint.gloss")
    m.decal([rect(-0.593, 0.672, -0.177, 0.793)], view, skin, YELLOW, 0.010, 0.0042, node="Back" + door, material="paint.gloss")
    m.text("$3.00 FIRST 1/5 MILE", 0.028, BLACK, (-0.385, 0.765), view, skin, 1.0, lift=0.0055, node="Back" + door)
    m.text("$0.50 EACH 1/5 MILE", 0.028, BLACK, (-0.385, 0.725), view, skin, 1.0, lift=0.0055, node="Back" + door)
    m.text("$1.00 NIGHT 8PM - 6AM", 0.022, BLACK, (-0.385, 0.690), view, skin, 1.0, lift=0.0055, node="Back" + door)
    m.text("7N46", 0.085, BLACK, (-1.78, 0.80), view, skin, 1.0, lift=0.003, material="paint.gloss")

# --- Sign of the roof, with an advertisement behind it
Y = 1.462
m.solid(join(brick((0, Y + 0.012, -0.13), (0.44, 0.012, 0.13), 0.008), both(brick((0.30, Y - 0.002, -0.13), (0.03, 0.02, 0.05), 0.008)), k=0.01), "#101113", 0.01, error=0.001, faces=300, reach=1.8)
sign = [(-0.40, Y + 0.024), (0.40, Y + 0.024), (0.355, Y + 0.165), (-0.355, Y + 0.165)]
m.solid(meet(slab(soft(sign, 0.03), "front", -0.23, -0.03, 0.012)), "#FFE9B0", 0.010, error=0.0012, faces=320, material="resin.glow", ao=0, reach=1.8)
for turn in (0, 180):
    here = mul(shift(0, Y + 0.095, -0.13), rot("y", turn), shift(0, 0, 0.1025))
    m.text("7N46", 0.088, BLACK, m=here)
    for x in (-0.27, 0.27):
        m.text("OFF", 0.030, BLACK, (x, 0.018), m=here)
        m.text("DUTY", 0.030, BLACK, (x, -0.022), m=here)

# --- Inside
m.look("carpet", "#17171A", layer(tone="1 + noise(300, 1)*0.25"))
m.box((1.70, 0.02, 1.76), "carpet", (0, 0.345, 0.17), material="cloth")
for x in (0.40, -0.40):
    seat(m, (x, 0.345, 0.30), "#26272C", 0.56, 0.56)
bench = join(brick((0, 0.60, -0.62), (0.72, 0.085, 0.27), 0.06), put(brick((0, 0.29, 0), (0.70, 0.30, 0.075), 0.06), (0, 0.62, -0.90), (-22, 0, 0)), k=0.03)
m.look("vinyl", "#1B1C20", layer(tone="1 - 0.5*((every(x + 0.12, 0.24) < 0.004) | (abs(x) < 0.004))"))
m.solid(bench, "vinyl", 0.016, error=0.003, faces=900, material="plain", smooth=60, reach=1.6)
dash = [(1.10, 0.62), (1.10, 0.985), (0.88, 0.995), (0.76, 0.975), (0.69, 0.915), (0.73, 0.78), (0.83, 0.62)]
m.look("dash", "#232428", layer("#15161A", "y > 0.95"), layer(tone="1 + noise(220, 1)*0.12"))
m.solid(join(slab(dash, "side", -0.80, 0.80, 0.03), brick((0.40, 0.975, 0.74), (0.21, 0.035, 0.07), 0.03), k=0.03), "dash", 0.014, error=0.002, faces=900, reach=1.6, smooth=50)
gauges(m, mul(shift(0.40, 0.920, 0.690), rot("y", 180), rot("x", -14)))
steering(m, (0.40, 0.900, 0.53))
m.box((0.30, 0.19, 0.02), "#060607", (0, 0.845, 0.698), 0.008)
m.box((0.17, 0.055, 0.012), "#12303A", (0, 0.905, 0.686), 0.003, material="resin.glow", ao=0)
m.text("88.5 FM", 0.022, "#8FE8FF", m=mul(shift(0, 0.905, 0.678), rot("y", 180)), material="resin.glow", ao=0)
for y in (0.78, 0.82, 0.86):
    m.box((0.20, 0.020, 0.012), "#3A3C40", (0, y, 0.686), 0.003)
for x in (-0.56, 0.68):
    m.box((0.16, 0.075, 0.012), "#08080A", (x, 0.90, 0.700), 0.004)
m.box((0.17, 0.075, 0.09), "#0B0C0D", (0, 1.030, 0.79), 0.012)
m.text("3.00", 0.044, "#FF2A12", m=mul(shift(0, 1.032, 0.7435), rot("y", 180)), material="resin.glow", ao=0)
# Partition, with its pane and the box of the money
m.box((1.44, 0.36, 0.022), "#26272B", (0, 0.80, -0.105), 0.006)
for x in (-0.62, 0.0, 0.62):
    m.box((0.026, 0.37, 0.026), STEEL, (x, 1.165, -0.105), 0.004, material="gunmetal")
m.box((1.26, 0.026, 0.026), STEEL, (0, 1.352, -0.105), 0.004, material="gunmetal")
m.box((0.24, 0.12, 0.09), "#55585C", (0, 0.93, -0.135), 0.01, material="gunmetal")
m.box((0.20, 0.13, 0.012), "#D9C46A", (0.36, 0.90, -0.120), 0.003)
m.text("TAXI RIDER", 0.020, BLACK, (0, 0.035), m=mul(shift(0.36, 0.90, -0.127), rot("y", 180)))
m.text("BILL OF RIGHTS", 0.014, BLACK, (0, 0.005), m=mul(shift(0.36, 0.90, -0.127), rot("y", 180)))
m.prism(rect(-0.61, 0.98, 0.61, 1.34), "front", -0.107, -0.103, "#D5DEDA", node="Partition", ao=0)
m.pane("Partition")
m.box((0.24, 0.06, 0.02), "#0A0A0B", (0, 1.345, 0.40), 0.009)
m.box((0.21, 0.042, 0.004), CHROME, (0, 1.345, 0.388), material="gunmetal.chrome")
for part, z in (("Front", 0.52), ("Back", -0.42)):
    m.solid(join(brick((0.875, 0.745, z), (0.035, 0.024, 0.21), 0.018), brick((0.905, 0.66, z), (0.015, 0.09, 0.30), 0.012), k=0.02), "#232428", 0.011, error=0.0015, faces=260, node=part + "L", twin=part + "R", mirror=True, reach=1.2, smooth=60)
    m.box((0.012, 0.026, 0.09), CHROME, (0.893, 0.835, z + 0.15), 0.005, node=part + "L", twin=part + "R", mirror=True, material="gunmetal.chrome")

# --- Wheels: steel, with a small cap, as cabs have
W = dict(node="Wheel")
tread = "a = atan2(z, y); s = abs(x); 0 - 0.006*(hypot(y, z) > 0.330)*((abs(s - 0.024) < 0.0045) | ((every(a*0.345 + s*0.35, 0.0542) < 0.0045) & (s > 0.034)))"
wheel_look(m)
section = f("q = abs(x) - 0.068; w = abs(hypot(y, z) - 0.2775) - 0.0225; hypot(max(q, 0), max(w, 0)) + min(max(q, w), 0) - 0.045")
tire = relief(section, tread)
m.solid(tire, "tire", 0.0065, faces=5200, error=0.0012, material="plain.rubber", reach=0.5, smooth=35, **W)
rim = [(0.112, 0.226), (0.118, 0.219), (0.112, 0.212), (0.100, 0.206), (0.070, 0.200), (0.040, 0.186), (0.028, 0.170), (0.034, 0.140), (0.050, 0.118), (0.054, 0.090), (0.046, 0.080), (0.046, 0)]
m.look("rim", "#5A5E66")
for k in range(12):
    a = math.radians(30 * k)
    p = (0.030, 0.156 * math.cos(a), 0.156 * math.sin(a))
    m.lathe([(0, 0.016), (1, 0.013), (1, 0)], p, (0.036, *p[1:]), "#050506", 10, ao=0, **W)
m.lathe([(0.5 + d, r) for d, r in rim], (-0.5, 0, 0), (0.5, 0, 0), "rim", 60, material="paint.gloss", smooth=50, **W)
m.lathe([(0, 0.074), (0.25, 0.073), (0.62, 0.060), (0.88, 0.036), (1, 0)], (0.046, 0, 0), (0.098, 0, 0), CHROME, 30, material="gunmetal.chrome", smooth=60, **W)
m.rod((-0.09, 0, 0), (-0.05, 0, 0), 0.21, "#1C1D1F", 24, **W)
for z in AXLES:
    for s in (1, -1):
        m.plan("wheel", "Wheel", float(s * TRACK), TIRE, z)

m.stop("-", (-0.95, 0.2, 1.00), (0.95, 0.98, 2.72))
m.stop("-", (-0.95, 0.2, -2.62), (0.95, 1.01, -1.05))
m.stop("-", (-0.92, 0.2, -1.05), (0.92, 0.36, 1.00))
m.stop("-", (-0.66, 1.41, -0.98), (0.66, 1.47, 0.30))
for s, x0, x1 in (("L", 0.86, 0.98), ("R", -0.98, -0.86)):
    m.stop("Front" + s, (x0, 0.31, -0.01), (x1, 1.00, 1.00))
    m.stop("Back" + s, (x0, 0.31, -1.05), (x1, 1.00, -0.01))
m.save("taxi")
