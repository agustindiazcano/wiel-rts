"""Desert marine: the skeleton and the gear of the marine of the game, in the camouflage of the desert and
without glasses. The face comes from the anatomy and the uniform is draped cloth (`wear.py`).

    blender -b --factory-startup -P tools/blender-lab/marine_desert.py -- FOLDER [texture size]"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from wear import *

out = start()
SIZE = int(sys.argv[-1]) if sys.argv[-1].isdigit() else 2048
SHOULDER, NECK = (0.21037, 0.53293, -0.02539), (0.0, 0.65876, -0.00202)  # those of marine.chr
ELBOW, WRIST = SHOULDER[0] + UPPER_ARM, SHOULDER[0] + UPPER_ARM + FOREARM
Y, Z = HIP + SHOULDER[1], SHOULDER[2]
F = frames(SHOULDER, NECK)

# --- Cloths and materials: arrays of points in, colors out
TAN, SAND, CLAY_, BROWN = c3(0x7C6F58), c3(0x92866F), c3(0x635542), c3(0x42382E)
COYOTE, WEB, STRAP = c3(0x5E503E), c3(0x695B48), c3(0x55493A)
BLACK, STEEL = c3(0x1A1B1D), c3(0x4A4D50)


def camo(p, n, size=0.0046):
    """Digital camouflage: noise read in square cells that follow the main side of the surface."""
    axis = np.abs(n).argmax(1)
    q = np.floor(p / size) * size
    deep = np.floor(p / 0.05) * 0.05
    rows = np.arange(len(p))
    q[rows, axis] = deep[rows, axis]
    q = q * A(1.0, 1.55, 1.0)
    a, b, c, d = (noise3(q + k, s, 2) for k, s in ((3.1, 17), (17.7, 23), (41.3, 30), (71.9, 52)))
    out_ = np.broadcast_to(TAN, p.shape).copy()
    out_[a + d * 0.35 > 0.20] = SAND
    out_[b + d * 0.40 > 0.26] = CLAY_
    out_[c + d * 0.45 > 0.42] = BROWN
    return out_


def cloth(p, n, l):
    return dust(camo(p, n) * grain(p), p), np.full(len(p), 0.90, np.float32)


def plain(color, rough=0.85, k=1.0):
    return lambda p, n, l: (dust(color * grain(p, k), p, 0.6), np.full(len(p), rough, np.float32))


surface = mesh

# --- Jacket with its rolled sleeves
body = blend(0.07, ball((0, 1.33, -0.012), (0.176, 0.225, 0.126)), ball((0, 1.08, 0.0), (0.166, 0.21, 0.124)), brick((0, 0.900, 0.000), (0.188, 0.18, 0.138), 0.10),
    both(limb((0.04, 1.500, -0.020), (SHOULDER[0], Y - 0.006, Z), 0.052, 0.070)))
sleeve = both(blend(0.03, limb((0.17, Y - 0.010, Z), (0.48, Y - 0.004, Z), 0.071, 0.060), limb((0.48, Y - 0.004, Z), (0.735, Y, Z), 0.060, 0.044)))
under = blend(0.05, ball((0, 1.33, -0.012), (0.150, 0.20, 0.104)), ball((0, 1.08, 0.0), (0.140, 0.20, 0.104)), brick((0, 0.900, 0.000), (0.162, 0.16, 0.112), 0.09),
    both(limb((0.04, 1.490, -0.020), (SHOULDER[0], Y - 0.004, Z), 0.040, 0.052)), both(limb((0.17, Y, Z), (0.48, Y, Z), 0.052, 0.042)), both(limb((0.48, Y, Z), (0.80, Y, Z), 0.042, 0.029)))
trim = lambda p: np.maximum(np.maximum(blend(0.05, body, sleeve)(p), 0.855 - p[:, 1]), arm_x(p) - 0.742)
jacket_bm, jacket_fine = drape(trim, under, (-0.77, 0.83, -0.20), (0.77, 1.63, 0.20), 4600, slack=lambda p: np.where((arm_x(p) > 0.21)[:, None], A(0.16, 0.03, 0.03), A(0.03, 0.10, 0.03)),
    pin=lambda p: np.maximum.reduce([step(arm_x(p), 0.715, 0.735), step(np.hypot(p[:, 0], p[:, 2] + 0.016), -0.085, -0.075) * 0 + step(p[:, 1], 1.525, 1.545), 0.25 * step(-p[:, 1], -0.885, -0.865)]),
    open_=lambda p: (arm_x(p) > 0.7395) | (p[:, 1] < 0.8575) | ((p[:, 1] > 1.535) & (arm_x(p) < 0.075)))


def jacket_look(p, n, l):
    c, r = cloth(p, n, l)
    x, y, z = arm_x(p), p[:, 1], p[:, 2]
    c = c * (1 - 0.40 * line(x - 0.690, 0.0012) * (y > 1.3))[:, None]
    # Patches on both sleeves; the angle goes around the arm from its top to the front
    a = np.arctan2(z - Z, y - Y) * 0.066
    for sign in (-1, 1):
        s = p[:, 0] * sign
        u, v = (s - 0.305) / 0.033, (a - 0.060) / 0.024
        inside = (np.abs(u) < 1) & (np.abs(v) < 1) & (y > 1.3)
        if sign < 0:  # a flag
            red = ((v + 1) * 3.5).astype(int) % 2 == 0
            flag = np.where(red[:, None], c3(0x7E3A34), c3(0xAFA898))
            blue = (u > 0.1) & (v < 0.05)
            star = (np.hypot((u * 9) % 1 - 0.5, (v * 7) % 1 - 0.5) < 0.26)
            flag = np.where(blue[:, None], np.where(star[:, None], c3(0xAFA898), c3(0x2E3850)), flag)
            c = np.where(inside[:, None], flag * grain(p), c)
        else:  # a mountain over a sun
            badge = np.where((np.hypot(u, v * 0.75 + 0.25) < 0.48)[:, None], c3(0x9A7C3E), c3(0x4C3A28))
            badge = np.where((v > -0.15 + np.abs(u) * 0.9)[:, None], c3(0x2E241A), badge)
            c = np.where(inside[:, None], badge * grain(p), c)
        rank = (np.abs(s - 0.362) < 0.016) & (np.abs(a - 0.060) < 0.022) & (y > 1.3)
        bars = np.abs(((a - 0.050 + np.abs(s - 0.362) * 0.8) / 0.0085) % 1 - 0.5) < 0.24
        c = np.where(rank[:, None], np.where(bars[:, None], c3(0x2A2118), c3(0x9D8058)), c)
    c = c * (1 - 0.55 * line(p[:, 0], 0.0016) * (z > 0) * (y < 1.52))[:, None]
    c = c * (1 - 0.30 * stitch(p[:, 0], y - 0.878))[:, None]
    return c, r


def jacket_relief(p, l):
    y, z = p[:, 1], p[:, 2]
    a = np.arctan2(z - Z, y - Y) * 0.066
    x = arm_x(p)
    patch = ((np.abs(x - 0.305) < 0.034) & (np.abs(a - 0.060) < 0.025) & (y > 1.3)) | ((np.abs(x - 0.362) < 0.017) & (np.abs(a - 0.060) < 0.023) & (y > 1.3))
    return weave(p) + patch * 0.0012 - line(p[:, 0], 0.0016) * (z > 0) * (y < 1.52) * 0.0016 - line(y - 0.878, 0.0012) * 0.0006 - line(x - 0.215 - (y - Y) * 0.2, 0.0012) * (y > 1.3) * 0.0010


add(jacket_bm, jacket_look, "jacket", layer=0, fine=jacket_fine, relief=jacket_relief)

# The collar stands around the neck, open at the front
throat = blend(0.02, limb((0, 1.500, -0.020), (0, 1.590, -0.018), 0.086, 0.070))


def collar(p):
    d = np.maximum(np.maximum(throat(p), -(throat(p) + 0.007)), p[:, 1] - 1.590 + p[:, 2] * 0.35)
    d = np.maximum(d, 1.505 - p[:, 1])
    return np.maximum(d, -(limb((0, 1.50, 0.060), (0, 1.66, 0.100), 0.012, 0.050)(p)))


add(surface(collar, (-0.11, 1.48, -0.13), (0.11, 1.64, 0.10), 0.0035, 420), cloth, "body", layer=0, shape=collar, relief=lambda p, l: weave(p))

# --- Trousers, in the axes of each leg
T, S = F[LT], F[LS]
pocket_at = T @ Matrix.Translation(V((0.092, -0.235, 0.002)))




def in_leg(p):
    return p @ np.array(T.inverted(), np.float32)[:3, :3].T + np.array(T.inverted(), np.float32)[:3, 3]


def leg(big, pocket):
    def f(p):
        q = in_leg(p)
        d = blend(0.05, limb((0.0, -0.02, -0.004), (0, -0.42, 0.004), 0.090 + big, 0.070 + big), limb((0, -0.42, 0.002), (0, -0.735, -0.020), 0.070 + big, 0.062 + big), ball((0.0, -0.05, -0.040), (0.080 + big, 0.11, 0.070 + big)))(q)
        if pocket:
            d = blend(0.014, lambda _: d, lambda _: brick((0.090, -0.250, 0.002), (0.014, 0.088, 0.074), 0.010)(q))(q)
        return np.maximum(d, -0.725 - q[:, 1])

    return f


left_leg = leg(0.006, True)
hips_ = lambda big: blend(0.06, ball((0, 0.930, 0.0), (0.150 + big, 0.105, 0.100 + big)), both(ball((0.07, 0.880, -0.036), (0.076 + big, 0.085, 0.064 + big))))
trousers = blend(0.045, hips_(0.006), both(left_leg))
trousers_bm, trousers_fine = drape(trousers, blend(0.03, hips_(-0.012), both(leg(-0.014, False))), (-0.29, 0.17, -0.19), (0.29, 1.05, 0.18), 4200, slack=lambda p: A(0.03, 0.13, 0.03) + 0 * p,
    pin=lambda p: np.maximum(step(p[:, 1], 0.955, 0.975), step(-p[:, 1], -0.215, -0.200)),
    open_=lambda p: (p[:, 1] > 1.0) | (np.where(p[:, 0] > 0, in_leg(p)[:, 1], in_leg(p * A(-1, 1, 1))[:, 1]) < -0.722))


def trousers_look(p, n, l):
    c, r = cloth(p, n, l)
    q = np.abs(p) * A(1, 0, 0) + p * A(0, 1, 1)
    q = q @ np.array(T.inverted(), np.float32)[:3, :3].T + np.array(T.inverted(), np.float32)[:3, 3]
    c = c * (1 - 0.35 * stitch(q[:, 1], q[:, 2] + 0.004) * (q[:, 0] > 0))[:, None]
    button = np.hypot(q[:, 1] + 0.182, np.abs(q[:, 2]) - 0.055) < 0.0065
    return np.where((button & (q[:, 0] > 0.09))[:, None], c3(0x4A3826), c), r


add(trousers_bm, trousers_look, "legs", layer=0, fine=trousers_fine, relief=lambda p, l: weave(p))


# --- Bands of the knee pads
leg_box = ((0.02, 0.05, -0.16), (0.27, 0.75, 0.15))
for y0 in (0.055, -0.075):
    b = band(left_leg, S, y0 - 0.014, y0 + 0.014, 0.0085)
    add(surface(b, *leg_box, 0.0048, 190), plain(STRAP), "legs", True, shape=b, relief=lambda p, l: every(p[:, 1], 0.0035) * 0.3)

pad = carve(0.004, blend(0.012, ball((0, -0.008, 0.050), (0.063, 0.092, 0.052)), brick((0, -0.008, 0.070), (0.045, 0.066, 0.022), 0.018)), brick((0, 0, -0.10), (0.2, 0.2, 0.135)))
pad_ = placed(S, pad)


def pad_look(p, n, l):
    edge = np.hypot(l[:, 0] / 0.052, (l[:, 1] + 0.008) / 0.080) > 0.93
    rivet = np.hypot(np.abs(l[:, 0]) - 0.034, np.abs(l[:, 1] + 0.008) - 0.050) < 0.0055
    c = np.where(edge[:, None], c3(0x51452F), c3(0x35322E)) * grain(p, 0.7)
    scratch = np.clip(noise3(l * A(1, 6, 1), 30, 2) - 0.28, 0, 1)[:, None]
    c = c + scratch * 0.25 * c3(0xC2AB82)
    return dust(np.where(rivet[:, None], STEEL, c), p, 0.7), np.where(edge, 0.8, 0.48).astype(np.float32)


pad_skin = dict(shape=pad_, m=None, relief=lambda p, l: 0 * p[:, 0])
bm = surface(pad, (-0.08, -0.12, 0.02), (0.08, 0.10, 0.12), 0.0042, 220)
add(bm, pad_look, "shin", True, m=S, shape=None, relief=lambda p, l: -line(np.hypot(l[:, 0] / 0.045, (l[:, 1] + 0.008) / 0.070) * 0.05 - 0.044, 0.0012) * 0.0012)


boots(S, c3(0x80705A), c3(0x685B49), c3(0x3E3428), c3(0x4B3A28))

# --- Head
EYES = V((0, HIP + NECK[1] + 0.1370, NECK[2] + 0.0745))
man = Head("male", EYES)
man.dress(4300, man.look(c3(0xA6765A), c3(0x945F52), c3(0x2A1C14), crop=c3(0x3A2C22), stubble=0.75), c3(0x55432E))

# --- Helmet: a shell with a cloth cover, its band, the mount and the chin strap
H = F[HEAD]
crown = blend(0.03, ball((0, 0.172, -0.012), (0.1200, 0.124, 0.142)), ball((0, 0.150, -0.030), (0.122, 0.100, 0.128)))


def helmet(l):
    x, y, z = np.abs(l[:, 0]), l[:, 1], l[:, 2]
    rim = np.interp(z, [-0.16, -0.05, 0.035, 0.075, 0.105, 0.14], [0.086, 0.088, 0.098, 0.150, 0.172, 0.176]).astype(np.float32)
    d = crown(l) - ridges(l, 14, 3) * 0.0022
    d = np.maximum(d, (rim - y) * 0.75)
    return np.maximum(d, -(crown(l) + 0.013))


def helmet_look(p, n, l):
    c, r = cloth(p, n, l)
    x, y, z = l.T
    inner = crown(l) < -0.006
    turn = np.arctan2(x, z) * 0.13
    strip = np.abs(y - 0.195) < 0.0095
    c = np.where(strip[:, None], c3(0x534A38) * grain(p, 2), c)
    c = c * (1 - 0.6 * (strip & (every(turn, 0.030) < 0.0008)))[:, None]
    c = np.where((strip & (np.abs(turn - 0.115) < 0.022))[:, None], np.where((np.abs(y - 0.195) < 0.0035)[:, None] & ((noise3(np.floor(l / 0.003) * 0.003, 300, 1) > 0))[:, None], c3(0x2A2118), c3(0x8E7F66)), c)
    rim = np.interp(z, [-0.16, -0.05, 0.035, 0.075, 0.105, 0.14], [0.086, 0.088, 0.098, 0.150, 0.172, 0.176])
    c = np.where((y < rim + 0.007)[:, None], c3(0x4B4234) * grain(p), c)
    c = np.where(inner[:, None], c3(0x26231E), c)
    seam = np.maximum(line(np.abs(x) - 0.062, 0.0012), line(z + 0.02, 0.0012) * (np.abs(x) > 0.062)) * (y > 0.206)
    return c * (1 - 0.40 * seam)[:, None], r


def helmet_relief(p, l):
    x, y, z = l.T
    strip = np.abs(y - 0.195) < 0.0095
    seam = np.maximum(line(np.abs(x) - 0.062, 0.0014), line(z + 0.02, 0.0014) * (np.abs(x) > 0.062)) * (y > 0.206)
    return weave(p) + strip * 0.0022 - seam * 0.0014


add(surface(helmet, (-0.14, 0.07, -0.18), (0.14, 0.32, 0.16), 0.0045, 1900), helmet_look, "head", m=H, shape=placed(H, helmet), relief=helmet_relief)


def mount_look(p, n, l):
    hole = np.hypot(l[:, 0], l[:, 1] - 0.224) < 0.0055
    return np.where(hole[:, None], c3(0x050505), c3(0x232426) * grain(p, 0.5)), np.full(len(p), 0.42, np.float32)


mount = join(box((0.034, 0.052, 0.012), (0, 0.222, 0.1235), 0.003, 1), box((0.046, 0.016, 0.014), (0, 0.196, 0.1310), 0.003, 1), box((0.040, 0.024, 0.016), (0, 0.183, 0.1320), 0.003, 1))
mount.transform(rot("x", 0))
add(mount, mount_look, "head", m=H @ Matrix.Translation(V((0, 0.0, 0.0))))


strap_black = lambda p, n, l: (BLACK * grain(p) * (1 + 0.5 * (every(p[:, 1] + p[:, 0] * 0.6, 0.004) < 0.0007))[:, None], np.full(len(p), 0.7, np.float32))
hug = BVHTree.FromPolygons([tuple(H.inverted() @ V(p)) for p in man.v], man.t.tolist())


def on_face(p, lift=0.0025):
    at, n, _, _ = hug.find_nearest(V(p))
    return at + n * lift


front_strap = [on_face(p) for p in ((0.083, 0.115, 0.038), (0.076, 0.092, 0.036), (0.066, 0.066, 0.042), (0.046, 0.046, 0.066), (0.022, 0.0415, 0.092), (0, 0.0405, 0.099))]
front_strap = front_strap + [V((-p.x, p.y, p.z)) for p in front_strap[-2::-1]]
add(ribbon(front_strap, 0.017, 0.0025, from_head((0, 0.10, 0.0))), strap_black, "head", m=H)
add(ribbon([on_face(p) for p in ((0.070, 0.074, 0.038), (0.074, 0.086, 0.004), (0.070, 0.100, -0.040), (0.058, 0.108, -0.070))], 0.013, 0.0025, from_head((0, 0.10, 0.0))), strap_black, "head", True, m=H)
nape = [on_face(p) for p in ((0.066, 0.104, -0.052), (0.040, 0.094, -0.090), (0, 0.090, -0.105))]
add(ribbon(nape + [V((-p.x, p.y, p.z)) for p in nape[-2::-1]], 0.024, 0.003, from_head((0, 0.10, 0.0))), strap_black, "head", m=H)

# --- Gloves
fore_m = bone((ELBOW, Y, Z), (WRIST, Y, Z), (0, -1, 0))


wrist_m = Matrix.Translation(V((WRIST, Y, Z))) @ fore_m.to_3x3().to_4x4()
grip = mirrored(hand((24, 46, 34), 3, (30, 38, 20), 3))
glove = lambda p: blend(0.010, lambda q: grip(q) - 0.0022, limb((0, 0.080, 0), (0, 0.0, 0), 0.0365, 0.031, (1.10, 1, 0.88)))(p)


def glove_look(p, n, l):
    x, y, z = l.T
    c = c3(0x77684F) * grain(p, 1.6)
    c = np.where(((n @ np.array(wrist_m.to_3x3(), np.float32))[:, 2] > 0.35)[:, None] & (y < 0.0)[:, None], c3(0x4A3C2C) * grain(p), c)
    knuckle = (np.abs(y + 0.088) < 0.013) & (z < -0.008) & (every(x + 0.0005, 0.0205) > 0.0025)
    c = np.where(knuckle[:, None], c3(0x2C2925), c)
    c = np.where(((np.abs(y - 0.022) < 0.011))[:, None], c3(0x5B4932) * grain(p), c)
    return c, np.where(knuckle, 0.5, 0.86).astype(np.float32)


def glove_relief(p, l):
    x, y, z = l.T
    knuckle = (np.abs(y + 0.088) < 0.013) & (z < -0.008) & (every(x + 0.0005, 0.0205) > 0.0025)
    return knuckle * 0.0022 + (np.abs(y - 0.022) < 0.011) * 0.0016 + weave(p) - line(y - 0.044, 0.0012) * 0.001


add(surface(lambda p: np.maximum(glove(p), p[:, 1] - 0.075), (-0.09, -0.21, -0.06), (0.09, 0.09, 0.10), 0.0030, 1800), glove_look, "hand", True, m=wrist_m, shape=placed(wrist_m, glove), relief=glove_relief, dense=1.15)
# --- Vest: a thick skin over the jacket, open at the neck and the arms
trunk_ = blend(0.06, ball((0, 1.33, -0.012), (0.176, 0.235, 0.126)), ball((0, 1.10, 0.0), (0.172, 0.20, 0.128)), both(limb((0.055, 1.500, -0.020), (0.14, 1.490, -0.022), 0.054, 0.052)))


def vest(p):
    x, y, z = arm_x(p), p[:, 1], p[:, 2]
    d = trunk_(p) - 0.017 - 0.003 * noise3(p, 7, 2)
    d = np.maximum(d, 1.030 - y)
    hole = limb((0.215, 1.395, -0.022), (0.215, 1.60, -0.022), 0.083, 0.090, (1, 1, 1.12))
    neck_ = blend(0.03, limb((0, 1.560, -0.02), (0, 1.75, 0.0), 0.088, 0.115), limb((0, 1.455, 0.18), (0, 1.62, 0.12), 0.030, 0.085))
    d = carve(0.012, lambda _: d, lambda q: hole(q * A(0, 1, 1) + np.abs(q) * A(1, 0, 0)), neck_)(p)
    return np.maximum(d, -(trunk_(p) + 0.02))


def webbing(p):
    """Rows of straps sewn on the vest: the row, and the seams that make the loops."""
    y, z = p[:, 1], p[:, 2]
    around = np.arctan2(p[:, 0], np.abs(z) + 0.05) * 0.19
    field = (y > 1.045) & (y < 1.375) & (np.abs(p[:, 0]) > 0.013)
    row = field & (((y - 1.045) / 0.038) % 1 < 0.64)
    return row, line(every(around, 0.0385), 0.0012) * row, around


def vest_look(p, n, l):
    row, seam, around = webbing(p)
    c = np.where(row[:, None], WEB * grain(p, 2.2), COYOTE * grain(p) * 0.80)
    c = c * (1 - 0.10 * (row & (every(p[:, 1], 0.0028) < 0.0006)))[:, None] * (1 - 0.55 * seam)[:, None]
    zip_ = (np.abs(p[:, 0]) < 0.006) & (p[:, 2] > 0) & (p[:, 1] < 1.45)
    c = np.where(zip_[:, None], np.where((every(p[:, 1], 0.005) < 0.0014)[:, None], c3(0xA79877), c3(0x3A3022)), c)
    return c, np.full(len(p), 0.88, np.float32)


def vest_relief(p, l):
    row, seam, _ = webbing(p)
    zip_ = (np.abs(p[:, 0]) < 0.006) & (p[:, 2] > 0) & (p[:, 1] < 1.45)
    return weave(p) * 1.5 + row * 0.0019 - seam * 0.0017 + zip_ * 0.0012


add(surface(vest, (-0.24, 1.0, -0.20), (0.24, 1.60, 0.20), 0.0052, 2700), vest_look, "body", shape=vest, relief=vest_relief)
on_vest = Stick(surface(trunk_, (-0.24, 0.95, -0.2), (0.24, 1.6, 0.2), 0.008))
over = on_vest.tree


for x, y, size in ((-0.060, 1.095, (0.078, 0.178, 0.040)), (0.034, 1.095, (0.078, 0.178, 0.040)), (-0.142, 1.100, (0.082, 0.170, 0.044)), (0.122, 1.095, (0.086, 0.130, 0.040))):
    pouch(size, on_vest(x, y), paint=camo, tape_=STRAP)
pouch((0.040, 0.112, 0.026), on_vest(-0.082, 1.262), flap=0.30, paint=camo, tape_=STRAP)
pouch((0.040, 0.112, 0.026), on_vest(-0.036, 1.262), flap=0.30, paint=camo, tape_=STRAP)
for x in (-0.115, 0.115):
    pouch((0.118, 0.150, 0.070), on_vest(x, 1.085, back=True), flap=0.46, paint=camo, tape_=STRAP)
for x in (-1, 1):
    pouch((0.090, 0.140, 0.042), on_vest(x, 1.10, side=True), flap=0.4, paint=camo, tape_=STRAP)
pouch((0.205, 0.330, 0.052), on_vest(0, 1.335, back=True), flap=0.26, paint=camo)
pouch((0.110, 0.034, 0.006), on_vest(0, 1.505, back=True, out_=0.020), flap=0.5, paint=lambda p, n: c3(0x8E7F66))

# Harness over the shoulders, straps of the chest and buckles
hug = over
stripe = lambda p, n, l: (WEB * grain(p, 2.2) * (1 - 0.35 * (every(p[:, 1] + p[:, 0] * 0.5, 0.0048) < 0.0009))[:, None] * 0.92, np.full(len(p), 0.86, np.float32))
ribs = lambda p, l: every(p[:, 1] + p[:, 0] * 0.5, 0.0048) * 0.35
trunk_out = lambda p: V((p.x, (p.y - 1.33) * 0.8, p.z))
harness = [on_face(p, 0.022) for p in ((0.128, 1.235, 0.13), (0.112, 1.33, 0.14), (0.100, 1.42, 0.13), (0.098, 1.50, 0.08), (0.098, 1.555, 0.02), (0.096, 1.555, -0.05), (0.092, 1.49, -0.11))]
add(ribbon(harness, 0.040, 0.005, trunk_out), stripe, "body", True, relief=ribs)
chest = [on_face(p, 0.026) for p in ((0.105, 1.405, 0.13), (0.05, 1.402, 0.14), (0, 1.400, 0.14))]
add(ribbon(chest + [V((-p.x, p.y, p.z)) for p in chest[-2::-1]], 0.022, 0.004, trunk_out), stripe, "body", relief=ribs)


def clip_look(p, n, l):
    slot = (np.abs(np.abs(l[:, 0]) - 0.012) < 0.0022) & (np.abs(l[:, 1]) < 0.009)
    return np.where(slot[:, None], c3(0x0A0A0A), c3(0x3B342A) * grain(p, 0.6)), np.full(len(p), 0.45, np.float32)


for x, y, turn in ((0, 1.400, 0), (0, 1.325, 0), (0, 1.225, 0), (0.100, 1.385, 90), (-0.100, 1.385, 90)):
    add(box((0.050, 0.027, 0.010), (0, 0, 0.004), 0.003, 1), clip_look, "body", m=on_vest(x, y, turn=turn, out_=0.028))
for y in (1.325, 1.225):
    for s in (-1, 1):
        add(box((0.050, 0.022, 0.004), (s * 0.045, 0, 0.0), 0.0), stripe, "body", m=on_vest(0, y, out_=0.024), relief=ribs)

# Drinking tube, radio with its antenna and cord, holster with the pistol
hose = [on_face(p, 0.034) for p in ((0.075, 1.47, -0.11), (0.080, 1.555, -0.03), (0.082, 1.53, 0.05), (0.085, 1.45, 0.12), (0.078, 1.375, 0.14), (0.045, 1.345, 0.14), (0.010, 1.365, 0.14), (-0.012, 1.40, 0.13))]
soft = curve_(hose)
add(tube(soft, 0.0068, 7), plain(c3(0x4B4234), 0.7), "body", smooth=80)
add(rod(hose[-1], hose[-1] + V((-0.016, 0.026, 0.0)), 0.0085, 10, 0.006), plain(c3(0x15161A), 0.4), "body")


def radio_look(p, n, l):
    grille = (np.abs(l[:, 0]) < 0.020) & (l[:, 1] < 0.010) & (l[:, 1] > -0.028) & (l[:, 2] > 0.018) & (every(l[:, 1], 0.0052) < 0.0012)
    return np.where(grille[:, None], c3(0x050505), c3(0x1E1F21) * grain(p, 0.8)), np.full(len(p), 0.5, np.float32)


radio_m = on_vest(-0.128, 1.485, out_=0.026, turn=-24)
add(join(box((0.056, 0.084, 0.032), (0, 0, 0.012), 0.008, 1), box((0.012, 0.016, 0.014), (0.016, 0.046, 0.010), 0.003, 1)), radio_look, "body", m=radio_m)
cord = [radio_m @ V(p) for p in ((0, -0.040, 0.010), (0.006, -0.070, 0.012), (0.002, -0.10, 0.006), (-0.02, -0.12, -0.006))]
add(tube(cord, 0.0038, 6), plain(BLACK, 0.6), "body", smooth=80)
holster_m = on_vest(0.128, 1.225, out_=0.026, turn=28)
pouch((0.070, 0.130, 0.034), holster_m, flap=0.30, paint=lambda p, n: c3(0x5C4E3A), tape_=STRAP)
gun = join(slab([(-0.016, 0.0), (0.014, 0.0), (0.024, 0.070), (-0.012, 0.074)], 0.013, 0.004, 1), slab([(-0.022, -0.020), (0.022, -0.020), (0.024, 0.006), (-0.022, 0.006)], 0.014, 0.003, 1))
add(gun, lambda p, n, l: (BLACK * grain(p) * (1 - 0.5 * ((every(l[:, 1], 0.004) < 0.0008) & (l[:, 1] > 0.012)))[:, None], np.full(len(p), 0.42, np.float32)), "body", m=holster_m @ Matrix.Translation(V((-0.004, 0.070, 0.016))) @ rot("y", 90))

write_character(out, "marine_desert", skins, SHOULDER, NECK, SIZE)
