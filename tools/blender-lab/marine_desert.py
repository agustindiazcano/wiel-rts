"""Desert marine: made from nothing after the look of the marine of the game, with its skeleton and
its gear, in the camouflage of the desert and without glasses. It writes a `.chr` and a `.tex`.

    blender -b --factory-startup -P tools/blender-lab/marine_desert.py -- FOLDER [texture size]"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from bake import *
from clay import *
from figure import *
from lab import *

out = start()
SIZE = int(sys.argv[-1]) if sys.argv[-1].isdigit() else 2048
SHOULDER, NECK = (0.21037, 0.53293, -0.02539), (0.0, 0.65876, -0.00202)  # those of marine.chr
ELBOW, WRIST = SHOULDER[0] + UPPER_ARM, SHOULDER[0] + UPPER_ARM + FOREARM
Y, Z = HIP + SHOULDER[1], SHOULDER[2]
F = frames(SHOULDER, NECK)
c3 = lambda h: np.array(srgb(h), np.float32)

# --- Cloths and materials: arrays of points in, colors out
TAN, SAND, CLAY_, BROWN = c3(0x97805C), c3(0xB5A17C), c3(0x775B3E), c3(0x4C3828)
COYOTE, WEB, STRAP = c3(0x7A6143), c3(0x8A7252), c3(0x665139)
BLACK, STEEL = c3(0x1A1B1D), c3(0x4A4D50)


def grain(p, k=1.0):
    return 1 + noise3(p, 420, 1)[:, None] * 0.07 * k + noise3(p, 9, 2)[:, None] * 0.10


def camo(p, n, size=0.0068):
    """Digital camouflage: noise read in square cells that follow the main side of the surface."""
    axis = np.abs(n).argmax(1)
    q = np.floor(p / size) * size
    deep = np.floor(p / 0.05) * 0.05
    rows = np.arange(len(p))
    q[rows, axis] = deep[rows, axis]
    q = q * A(1.0, 1.55, 1.0)
    a, b, c, d = (noise3(q + k, s, 2) for k, s in ((3.1, 15), (17.7, 19), (41.3, 24), (71.9, 34)))
    out_ = np.broadcast_to(TAN, p.shape).copy()
    out_[a + d * 0.35 > 0.20] = SAND
    out_[b + d * 0.40 > 0.26] = CLAY_
    out_[c + d * 0.45 > 0.42] = BROWN
    return out_


def dust(c, p, k=1.0):
    low = np.clip((0.55 - p[:, 1]) / 0.5, 0, 1)[:, None] * 0.35 + np.clip(noise3(p, 5, 2), 0, 1)[:, None] * 0.12
    return c + (c3(0xA8936E) - c) * np.clip(low * k, 0, 0.7)


def cloth(p, n, l):
    return dust(camo(p, n) * grain(p), p), np.full(len(p), 0.90, np.float32)


weave = lambda p: noise3(p, 520, 1) * 0.00016


def plain(color, rough=0.85, k=1.0):
    return lambda p, n, l: (dust(color * grain(p, k), p, 0.6), np.full(len(p), rough, np.float32))


def line(x, wide):
    """1 on a line at x = 0, 0 away from it."""
    return np.clip(1.5 - np.abs(x) / wide, 0, 1)


every = lambda x, pitch: np.abs((x / pitch) % 1 - 0.5) * pitch  # distance to the closest of many lines
stitch = lambda along, away: line(away, 0.0009) * (((along / 0.0045) % 1) < 0.62)

skins = []


def add(bm, look, rig, both_=False, **kw):
    skins.append(Skin(bm, look, rig, **kw))
    if both_:
        p = Piece(bm.copy()).mirror()
        k = dict(kw)
        flip = Matrix.Scale(-1, 4, V((1, 0, 0)))
        if k.get("shape"):
            k["shape"] = mirrored(k["shape"])
        if k.get("relief"):
            one = k["relief"]
            k["relief"] = lambda q, l: one(q * A(-1, 1, 1), l)
        m = k.pop("m", None)
        s = Skin(p.bm, look, rig, **k)
        if m is not None:
            s.inv = np.array((flip @ m).inverted(), np.float32)
        skins.append(s)


def surface(shape, lo, hi, step_, faces):
    return mesh(shape, lo, hi, step_, faces)


def ridges(p, k, seed=0.0):
    """Folds of cloth: noise that is sharp at the top."""
    return (0.5 - np.abs(noise3(p + seed, k, 2))) * 2


# --- Jacket with its rolled sleeves
arm_x = lambda p: np.abs(p[:, 0])
body = blend(0.07, ball((0, 1.33, -0.012), (0.168, 0.225, 0.118)), ball((0, 1.08, 0.0), (0.160, 0.21, 0.118)), brick((0, 0.900, 0.000), (0.184, 0.18, 0.134), 0.10),
    both(limb((0.04, 1.515, -0.020), (SHOULDER[0], Y, Z), 0.052, 0.064)))
sleeve = both(limb((0.17, Y - 0.008, Z), (0.45, Y - 0.002, Z), 0.067, 0.056))
collar = blend(0.02, limb((0, 1.50, -0.016), (0, 1.605, -0.012), 0.082, 0.072))


def jacket(p):
    d = blend(0.05, body, sleeve)(p)
    x, y, z = arm_x(p), p[:, 1], p[:, 2]
    near_arm = step(x, 0.16, 0.24) * step(y, 1.28, 1.36)
    q = p * A(3.2, 1, 1)
    folds = ridges(q, 13) * 0.0050 * near_arm + ridges(p * A(1, 2.3, 1), 9, 5.0) * 0.0042 * (1 - near_arm) * (1 - step(y, 1.25, 1.42))
    d = d - folds + 0.002
    # The skirt opens a little and ends straight
    d = d - 0.020 * step(-y, -1.0, -0.87)
    d = np.maximum(d, 0.862 + 0.004 * np.sin(p[:, 0] * 30) - y)
    d = np.minimum(d, np.maximum(collar(p) - 0.004, -(limb((0, 1.50, 0.075), (0, 1.66, 0.115), 0.030, 0.062)(p))))
    d = np.maximum(d, y - 1.606 + z * 0.10)
    d = np.maximum(d, -(limb((0, 1.52, -0.016), (0, 1.70, -0.008), 0.060, 0.066)(p)))
    # Rolled sleeve: two turns of the cloth
    roll = np.hypot(y - Y + 0.002, z - Z)
    cuff = np.maximum(roll - 0.0640 - 0.0035 * np.cos((x - 0.4325) * 105) - ridges(p, 16) * 0.003, np.abs(x - 0.4325) - 0.036)
    d = np.maximum(np.minimum(d, cuff), -np.maximum(roll - 0.050, 0.440 - x))
    return np.maximum(d, x - 0.470)


def jacket_look(p, n, l):
    c, r = cloth(p, n, l)
    x, y, z = arm_x(p), p[:, 1], p[:, 2]
    cuff = (x > 0.3965) & (y > 1.3)
    c = np.where(cuff[:, None], c3(0xA39579) * grain(p, 1.5), c)
    c = np.where(((y > 1.50) & (np.hypot(p[:, 0], z + 0.012) < 0.068))[:, None], c3(0xA9946F) * grain(p), c)
    # Patches on both sleeves; the angle goes around the arm from its top to the front
    a = np.arctan2(z - Z, y - Y) * 0.066
    for sign in (-1, 1):
        s = p[:, 0] * sign
        u, v = (s - 0.305) / 0.033, (a - 0.060) / 0.024
        inside = (np.abs(u) < 1) & (np.abs(v) < 1) & (y > 1.3)
        if sign < 0:  # a flag
            red = ((v + 1) * 3.5).astype(int) % 2 == 0
            flag = np.where(red[:, None], c3(0xA83A34), c3(0xD8D2C4))
            blue = (u > 0.1) & (v < 0.05)
            star = (np.hypot((u * 9) % 1 - 0.5, (v * 7) % 1 - 0.5) < 0.26)
            flag = np.where(blue[:, None], np.where(star[:, None], c3(0xD8D2C4), c3(0x2B3C68)), flag)
            c = np.where(inside[:, None], flag * grain(p), c)
        else:  # a mountain over a sun
            badge = np.where((np.hypot(u, v * 0.75 + 0.25) < 0.48)[:, None], c3(0xC79A3C), c3(0x4C3A28))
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


add(surface(jacket, (-0.49, 0.84, -0.17), (0.49, 1.63, 0.17), 0.0055, 4300), jacket_look, "jacket", layer=0, shape=jacket, relief=jacket_relief)

# --- Trousers, in the axes of each leg
T, S = F[LT], F[LS]
pocket_at = T @ Matrix.Translation(V((0.092, -0.235, 0.002)))


def left_leg(p):
    q = p @ np.array(T.inverted(), np.float32)[:3, :3].T + np.array(T.inverted(), np.float32)[:3, 3]
    y = q[:, 1]
    d = blend(0.05, limb((0.0, -0.02, -0.004), (0, -0.42, 0.004), 0.094, 0.078), limb((0, -0.42, 0.002), (0, -0.70, -0.020), 0.078, 0.074), ball((0, -0.655, -0.022), (0.083, 0.060, 0.083)), ball((0.0, -0.05, -0.050), (0.090, 0.11, 0.075)))(q)
    knee = np.exp(-(((y + 0.42) / 0.12) ** 2)) + 0.75 * np.exp(-(((y + 0.66) / 0.09) ** 2)) + 0.45
    d = d - ridges(q * A(1, 2.6, 1), 8.5, 2.0) * 0.0056 * knee + 0.002
    pocket = brick((0.092, -0.235, 0.002), (0.017, 0.088, 0.078), 0.012)(q) - ridges(q, 12) * 0.002
    flap = brick((0.096, -0.168, 0.002), (0.0185, 0.026, 0.081), 0.008)(q)
    d = np.minimum(blend(0.012, lambda _: d, lambda _: pocket)(q), flap)
    return np.maximum(d, -0.735 - y)


hips_ = blend(0.06, ball((0, 0.930, 0.0), (0.158, 0.105, 0.108)), both(ball((0.07, 0.880, -0.040), (0.082, 0.085, 0.072))))
trousers = blend(0.045, hips_, both(left_leg))


def trousers_look(p, n, l):
    c, r = cloth(p, n, l)
    q = np.abs(p) * A(1, 0, 0) + p * A(0, 1, 1)
    q = q @ np.array(T.inverted(), np.float32)[:3, :3].T + np.array(T.inverted(), np.float32)[:3, 3]
    c = c * (1 - 0.35 * stitch(q[:, 1], q[:, 2] + 0.004) * (q[:, 0] > 0))[:, None]
    button = np.hypot(q[:, 1] + 0.182, np.abs(q[:, 2]) - 0.055) < 0.0065
    return np.where((button & (q[:, 0] > 0.09))[:, None], c3(0x4A3826), c), r


add(surface(trousers, (-0.27, 0.17, -0.18), (0.27, 1.04, 0.17), 0.0055, 4000), trousers_look, "legs", layer=0, shape=trousers, relief=lambda p, l: weave(p))


# --- Bands that hug a shape
def band(shape, m, y0, y1, thick):
    inv = np.array(m.inverted(), np.float32)

    def f(p):
        y = p @ inv[1, :3] + inv[1, 3]
        return np.maximum(shape(p) - thick, np.abs(y - (y0 + y1) / 2) - abs(y1 - y0) / 2)

    return f


leg_box = ((0.02, 0.05, -0.16), (0.27, 0.75, 0.15))
for y0 in (0.055, -0.075):
    b = band(left_leg, S, y0 - 0.014, y0 + 0.014, 0.0055)
    add(surface(b, *leg_box, 0.0048, 190), plain(STRAP), "legs", True, shape=b, relief=lambda p, l: every(p[:, 1], 0.0035) * 0.3)

pad = carve(0.004, blend(0.012, ball((0, -0.008, 0.050), (0.063, 0.092, 0.052)), brick((0, -0.008, 0.070), (0.045, 0.066, 0.022), 0.018)), brick((0, 0, -0.10), (0.2, 0.2, 0.135)))
pad_ = placed(S, pad)


def pad_look(p, n, l):
    edge = np.hypot(l[:, 0] / 0.052, (l[:, 1] + 0.008) / 0.080) > 0.93
    rivet = np.hypot(np.abs(l[:, 0]) - 0.034, np.abs(l[:, 1] + 0.008) - 0.050) < 0.0055
    c = np.where(edge[:, None], c3(0x5B4731), c3(0x3A3530)) * grain(p, 0.7)
    scratch = np.clip(noise3(l * A(1, 6, 1), 30, 2) - 0.28, 0, 1)[:, None]
    c = c + scratch * 0.25 * c3(0xC2AB82)
    return dust(np.where(rivet[:, None], STEEL, c), p, 0.7), np.where(edge, 0.8, 0.48).astype(np.float32)


pad_skin = dict(shape=pad_, m=None, relief=lambda p, l: 0 * p[:, 0])
bm = surface(pad, (-0.08, -0.12, 0.02), (0.08, 0.10, 0.12), 0.0042, 220)
add(bm, pad_look, "shin", True, m=S, shape=None, relief=lambda p, l: -line(np.hypot(l[:, 0] / 0.045, (l[:, 1] + 0.008) / 0.070) * 0.05 - 0.044, 0.0012) * 0.0012)


# --- Boots, in the axes of the shin; the ground is at y = -0.5
G = -SHIN - BOOT
shaft = limb((0, -0.29, -0.022), (0, -0.44, -0.020), 0.054, 0.049)
upper_boot = blend(0.05, shaft, limb((0, G + 0.060, -0.040), (0, G + 0.055, 0.02), 0.043, 0.044), limb((0, G + 0.075, 0.01), (0.002, G + 0.046, 0.115), 0.040, 0.035, (1.06, 1, 1)), ball((0.002, G + 0.046, 0.122), (0.044, 0.034, 0.040)))


def sole(p):
    """The outline of the boot, a little wider, with a notch before the heel."""
    q = p.copy()
    q[:, 1] = G + 0.046
    d = np.maximum(upper_boot(q) - 0.0045, p[:, 1] - G - 0.026)
    return np.maximum(d, np.minimum(p[:, 1] - G - 0.008, 0.026 - np.abs(p[:, 2] + 0.002)))


def boot(p):
    d = np.minimum(blend(0.003, upper_boot, sole)(p), 9)
    return np.maximum(d, G + 0.0005 - p[:, 1])


def tongue(p):
    """Along the laces, how far a point is to the side, and whether it is at the front."""
    up = p[:, 1] - G
    front = (p[:, 2] > -0.005) & (up > 0.075) & (up < 0.205) & ((p[:, 2] < 0.075) | (up > 0.09))
    return up, p[:, 0], front


def boot_look(p, n, l):
    up, x, front = tongue(l)
    leather = c3(0x957650) * grain(p, 1.4) * (1 - np.clip(noise3(l, 26, 2), 0, 1)[:, None] * 0.35)
    c = np.where((up < 0.0255)[:, None], c3(0x7A6248) * grain(p), leather)
    c = np.where((up < 0.0125)[:, None], c3(0x3E3428), c)
    lace = front & (np.abs(x) < 0.024) & ((every(up + np.abs(x) * 0.55, 0.0165) < 0.0026) | (np.abs(np.abs(x) - 0.022) < 0.0028))
    c = np.where((front & (np.abs(x) < 0.018))[:, None], c * 0.72, c)
    c = np.where(lace[:, None], c3(0x4B3A28), c)
    seam = np.maximum(line(l[:, 2] - 0.066 - np.abs(x) * 0.25, 0.0011), line(up - 0.128 - l[:, 2] * 0.35, 0.0011) * (l[:, 2] < 0.0))
    return dust(c * (1 - 0.45 * seam)[:, None], p, 0.5), np.where(up < 0.0255, 0.75, 0.88).astype(np.float32)


def boot_relief(p, l):
    up, x, front = tongue(l)
    lace = front & (np.abs(x) < 0.024) & ((every(up + np.abs(x) * 0.55, 0.0165) < 0.0026))
    tread = (up < 0.0125) * (every(l[:, 2], 0.016) < 0.0035)
    return lace * 0.0018 - tread * 0.003 + noise3(l, 190, 1) * 0.00025 - line(l[:, 2] - 0.066 - np.abs(x) * 0.25, 0.0011) * 0.0008


add(surface(boot, (-0.07, G - 0.02, -0.11), (0.07, -0.27, 0.19), 0.0038, 1150), boot_look, "shin", True, m=S, shape=placed(S, boot), relief=boot_relief)

# --- Head, with the face of the statue a little harder
face = skull(open_=0.86, stern=1.0)
at_head = F[HEAD] @ Matrix.Diagonal((1.0, 1.0, 1.0, 1.0))


def skin_look(p, n, l):
    x, y, z = np.abs(l[:, 0]), l[:, 1], l[:, 2]
    c = c3(0xB98560) * (1 + noise3(l, 60, 3)[:, None] * 0.10)
    red = np.exp(-(((x - 0.043) / 0.020) ** 2) - ((y - 0.105) / 0.020) ** 2) * (z > 0.03) * 0.8 + np.exp(-((x / 0.014) ** 2) - ((y - 0.108) / 0.014) ** 2) * (z > 0.09) + (x > 0.070) * (y > 0.09) * 0.8
    c = c * (1 - np.clip(red, 0, 1)[:, None] * A(0.02, 0.17, 0.20))
    jaw = step(-y, -0.094, -0.060) * step(z, -0.01, 0.03) * step(y, 0.012, 0.030)
    stub = np.clip(jaw + np.exp(-((x / 0.026) ** 2) - ((y - 0.0885) / 0.005) ** 2) * (z > 0.08), 0, 1) * (0.55 + 0.6 * noise3(l, 700, 1))
    c = c * (1 - np.clip(stub, 0, 1)[:, None] * A(0.42, 0.37, 0.31))
    lips = (((x / 0.0265) ** 2 + ((y - 0.0765 - 0.0015) / np.where(y > 0.0768, 0.0062, 0.0080)) ** 2) < 1) & (z > 0.085)
    c = np.where(lips[:, None], c3(0xA66E56) * (1 + noise3(l * A(6, 1, 1), 160, 1)[:, None] * 0.12), c)
    c = np.where(((np.abs(y - 0.0768 + x * 0.05) < 0.0011) & (x < 0.026) & (z > 0.085))[:, None], c3(0x4A2620), c)
    # Brows, lids and eyes
    k = np.clip((x - 0.011) / 0.040, 0, 1)
    brow = np.abs(y - (0.1500 + 0.0085 * np.sin(k * 2.4))) < 0.0044 * (1 - k * 0.5)
    hair_ = noise3(l * A(1, 2.2, 1), 520, 1) > -0.42
    c = np.where((brow & hair_ & (x > 0.010) & (x < 0.052) & (z > 0.05))[:, None], c3(0x3B2719), c)
    e = np.stack([x - 0.0318, y - 0.1370, z - 0.0765], 1)
    r = np.linalg.norm(e, axis=1)
    slit = (e[:, 0] / 0.0132) ** 2 + ((y - 0.1360) / 0.0044) ** 2
    rim = (slit > 0.80) & (slit < 1.75) & (z > 0.078)
    c = np.where((rim & (y > 0.1360))[:, None], c3(0x2B1A12), np.where(rim[:, None], c * 0.72, c))
    ball_ = (slit < 0.92) & (r < 0.0142) & (z > 0.078)
    away = np.hypot(e[:, 0], y - 0.1366)
    iris = np.where((away < 0.0022)[:, None], c3(0x050505), np.where((away < 0.0050)[:, None], c3(0x4E3A22) * (1 + 0.5 * noise3(l, 900, 1))[:, None], np.where((away < 0.0057)[:, None], c3(0x1E1610), c3(0xD6CDC2))))
    iris = np.where((np.hypot(e[:, 0] - 0.0016, y - 0.1386) < 0.0010)[:, None], A(1, 1, 1), iris)
    c = np.where(ball_[:, None], iris, c)
    crop = (z < 0.022 - (y - 0.12) * 0.1) & (y > 0.088 + np.clip(-z, 0, 0.06) * -0.35) & (x < 0.0765)
    c = np.where((crop & (noise3(l, 800, 1) > -0.45))[:, None], c3(0x3A281B) * grain(p), c)
    return c, np.where(ball_, 0.18, np.where(lips, 0.55, 0.60)).astype(np.float32)


bm = surface(lambda p: np.maximum(np.maximum(face(p), p[:, 1] - 0.215), -0.075 - p[:, 1]), (-0.10, -0.08, -0.14), (0.10, 0.23, 0.14), 0.0021, 4300)
head_shape = placed(F[HEAD], face)
add(bm, skin_look, "neck", m=F[HEAD], shape=head_shape, dense=1.9, relief=lambda p, l: noise3(l, 480, 1) * 0.00010)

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
    c = np.where(strip[:, None], c3(0x5E5236) * grain(p, 2), c)
    c = c * (1 - 0.6 * (strip & (every(turn, 0.030) < 0.0008)))[:, None]
    c = np.where((strip & (np.abs(turn - 0.115) < 0.022))[:, None], np.where((np.abs(y - 0.195) < 0.0035)[:, None] & ((noise3(np.floor(l / 0.003) * 0.003, 300, 1) > 0))[:, None], c3(0x2A2118), c3(0xB39A6E)), c)
    rim = np.interp(z, [-0.16, -0.05, 0.035, 0.075, 0.105, 0.14], [0.086, 0.088, 0.098, 0.150, 0.172, 0.176])
    c = np.where((y < rim + 0.007)[:, None], c3(0x54472F) * grain(p), c)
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


def ribbon(path, wide, thick, out_):
    """A flat strap along `path`; `out_(p)` says which way its face looks."""
    pts = [V(p) for p in path]
    fine = []
    for i in range(len(pts) - 1):
        a, b, c, d = pts[max(i - 1, 0)], pts[i], pts[i + 1], pts[min(i + 2, len(pts) - 1)]
        for k in range(4):
            t = k / 4
            fine.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3))
    fine.append(pts[-1])
    bm, rows = bmesh.new(), []
    for i, p in enumerate(fine):
        along = (fine[min(i + 1, len(fine) - 1)] - fine[max(i - 1, 0)]).normalized()
        n = V(out_(p))
        n = (n - along * n.dot(along)).normalized()
        s = along.cross(n)
        rows.append([bm.verts.new(p + s * a * wide / 2 + n * b * thick) for a, b in ((-1, 0), (-1, 1), (1, 1), (1, 0))])
    for a, b in zip(rows, rows[1:]):
        for k in range(4):
            bm.faces.new((a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]))
    bm.faces.new(rows[0][::-1])
    bm.faces.new(rows[-1])
    outward(bm)
    return bm


strap_black = lambda p, n, l: (BLACK * grain(p) * (1 + 0.5 * (every(p[:, 1] + p[:, 0] * 0.6, 0.004) < 0.0007))[:, None], np.full(len(p), 0.7, np.float32))
from_head = lambda c: (lambda p: p - V(c))
hug = BVHTree.FromBMesh(surface(lambda p: face(p), (-0.10, -0.08, -0.14), (0.10, 0.30, 0.14), 0.005, None))


def on_face(p, lift=0.0025):
    at, n, _, _ = hug.find_nearest(V(p))
    return at + n * lift


front_strap = [on_face(p) for p in ((0.083, 0.115, 0.038), (0.076, 0.092, 0.036), (0.066, 0.066, 0.042), (0.046, 0.046, 0.066), (0.022, 0.0415, 0.092), (0, 0.0405, 0.099))]
front_strap = front_strap + [V((-p.x, p.y, p.z)) for p in front_strap[-2::-1]]
add(ribbon(front_strap, 0.017, 0.0025, from_head((0, 0.10, 0.0))), strap_black, "head", m=H)
add(ribbon([on_face(p) for p in ((0.070, 0.074, 0.038), (0.074, 0.086, 0.004), (0.070, 0.100, -0.040), (0.058, 0.108, -0.070))], 0.013, 0.0025, from_head((0, 0.10, 0.0))), strap_black, "head", True, m=H)
nape = [on_face(p) for p in ((0.066, 0.104, -0.052), (0.040, 0.094, -0.090), (0, 0.090, -0.105))]
add(ribbon(nape + [V((-p.x, p.y, p.z)) for p in nape[-2::-1]], 0.024, 0.003, from_head((0, 0.10, 0.0))), strap_black, "head", m=H)

# --- Forearms, gloves and a watch
fore_m = bone((ELBOW, Y, Z), (WRIST, Y, Z), (0, -1, 0))
fore = mirrored(forearm(FOREARM, 1.10))


def arm_look(p, n, l):
    vein = np.clip(1 - np.abs(noise3(l * A(1, 0.35, 1), 34, 2)) * 14, 0, 1)
    c = c3(0xB07C58) * (1 + noise3(l, 40, 3)[:, None] * 0.12) * (1 - 0.10 * vein)[:, None]
    hairs = (noise3(l * A(3, 1, 3), 330, 1) > 0.52) & (l[:, 2] < 0.012)
    return np.where(hairs[:, None], c * 0.72, c), np.full(len(p), 0.60, np.float32)


add(surface(lambda p: np.maximum(fore(p), np.abs(p[:, 1] + 0.108) - 0.142), (-0.07, -0.27, -0.07), (0.07, 0.05, 0.07), 0.0042, 360), arm_look, "arm", True, layer=0, m=fore_m, shape=placed(fore_m, fore),
    relief=lambda p, l: np.clip(1 - np.abs(noise3(l * A(1, 0.35, 1), 34, 2)) * 9, 0, 1) * 0.0010)
wrist_m = Matrix.Translation(V((WRIST, Y, Z))) @ fore_m.to_3x3().to_4x4()
grip = mirrored(hand((24, 46, 34), 3, (30, 38, 20), 3))
glove = lambda p: blend(0.010, lambda q: grip(q) - 0.0022, limb((0, 0.045, 0), (0, 0.0, 0), 0.0345, 0.031, (1.10, 1, 0.88)))(p)


def glove_look(p, n, l):
    x, y, z = l.T
    c = c3(0x8A7050) * grain(p, 1.6)
    c = np.where(((n @ np.array(wrist_m.to_3x3(), np.float32))[:, 2] > 0.35)[:, None] & (y < 0.0)[:, None], c3(0x4A3C2C) * grain(p), c)
    knuckle = (np.abs(y + 0.088) < 0.013) & (z < -0.008) & (every(x + 0.0005, 0.0205) > 0.0025)
    c = np.where(knuckle[:, None], c3(0x2C2925), c)
    c = np.where(((np.abs(y - 0.022) < 0.011))[:, None], c3(0x5B4932) * grain(p), c)
    return c, np.where(knuckle, 0.5, 0.86).astype(np.float32)


def glove_relief(p, l):
    x, y, z = l.T
    knuckle = (np.abs(y + 0.088) < 0.013) & (z < -0.008) & (every(x + 0.0005, 0.0205) > 0.0025)
    return knuckle * 0.0022 + (np.abs(y - 0.022) < 0.011) * 0.0016 + weave(p) - line(y - 0.044, 0.0012) * 0.001


add(surface(lambda p: np.maximum(glove(p), p[:, 1] - 0.052), (-0.09, -0.21, -0.06), (0.09, 0.07, 0.10), 0.0030, 1700), glove_look, "hand", True, m=wrist_m, shape=placed(wrist_m, glove), relief=glove_relief, dense=1.15)
watch_m = wrist_m @ Matrix.Translation(V((0, 0.068, 0)))
add(modify(rod((0, -0.011, 0), (0, 0.011, 0), 0.0345, 14), "BEVEL", width=0.002, segments=1), strap_black, "hand", m=watch_m @ Matrix.Diagonal((1.06, 1, 0.92, 1)))


def dial(p, n, l):
    x, y = l[:, 0], l[:, 1]
    r, a = np.hypot(x, y), np.arctan2(y, x)
    mark = (r > 0.0115) & (r < 0.0145) & (every(a, math.tau / 12) < 0.09)
    hand_ = ((np.abs(y) < 0.0008) & (x > -0.001) & (x < 0.010)) | ((np.abs(x) < 0.0008) & (y > -0.001) & (y < 0.012))
    return np.where(((mark | hand_) & (l[:, 2] < -0.0045))[:, None], c3(0xD8E2C8), c3(0x17181A)), np.full(len(p), 0.30, np.float32)


add(modify(rod((0, 0, -0.006), (0, 0, 0.004), 0.0185, 20), "BEVEL", width=0.0015, segments=1), dial, "hand", m=watch_m @ Matrix.Translation(V((0, 0, -0.0335))))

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
over = BVHTree.FromBMesh(surface(trunk_, (-0.24, 0.95, -0.2), (0.24, 1.6, 0.2), 0.008, None))


def on_vest(x, y, back=False, turn=0.0, out_=0.018, side=False):
    """Axes of something stuck to the vest: +Z looks outside."""
    o, d = ((V((0.6 * (1 if x > 0 else -1), y, 0.0)), V((-1 if x > 0 else 1, 0, 0))) if side else (V((x, y, -0.6 if back else 0.6)), V((0, 0, 1 if back else -1))))
    at, n, _, _ = over.ray_cast(o, d)
    n = V((n.x, n.y * 0.35, n.z)).normalized()
    x_ = V((0, 1, 0)).cross(n).normalized()
    return Matrix.Translation(at + n * out_) @ Matrix((x_, n.cross(x_), n)).transposed().to_4x4() @ rot("z", turn)


def pouch(size, m, rig="body", flap=0.42, look="camo", buckle=True, turn=0.0):
    """A cloth box with a flap, a seam around it and a strap with its buckle."""
    w, h, d = size
    shape = lambda p: np.minimum(brick((0, 0, d / 2), (w / 2, h / 2, d / 2), 0.011)(p) - 0.0035 * np.cos(p[:, 0] / w * 3) * np.cos(p[:, 1] / h * 3) - noise3(p, 24, 2) * 0.0016, brick((0, h / 2 - h * flap / 2 + 0.003, d / 2 + 0.002), (w / 2 + 0.0025, h * flap / 2, d / 2 + 0.0035), 0.009)(p))

    def look_(p, n, l):
        c = camo(p, n) if isinstance(look, str) else np.broadcast_to(look, p.shape)
        c = c * grain(p)
        edge = np.minimum(w / 2 - np.abs(l[:, 0]), h / 2 - np.abs(l[:, 1]))
        c = c * (1 - 0.35 * stitch(l[:, 0] + l[:, 1], edge - 0.006) - 0.4 * line(l[:, 1] - (h / 2 - h * flap + 0.003), 0.0020))[:, None]
        if buckle:
            tape = (np.abs(l[:, 0]) < 0.0125) & (l[:, 2] > d * 0.55)
            clip = tape & (np.abs(l[:, 1] - (h / 2 - h * flap - 0.004)) < 0.012)
            c = np.where(tape[:, None], STRAP * grain(p, 2), c)
            c = np.where(clip[:, None], c3(0x2A2723), c)
        return c, np.full(len(p), 0.88, np.float32)

    def relief(p, l):
        r = weave(p) - line(np.minimum(w / 2 - np.abs(l[:, 0]), h / 2 - np.abs(l[:, 1])) - 0.006, 0.0014) * 0.0009
        if buckle:
            tape = (np.abs(l[:, 0]) < 0.0125) & (l[:, 2] > d * 0.55)
            r = r + tape * 0.0014 + (tape & (np.abs(l[:, 1] - (h / 2 - h * flap - 0.004)) < 0.012)) * 0.0025
        return r

    k = 0.02
    m = m @ rot("z", turn)
    faces = 210 if w * h > 0.012 else 160
    add(mesh(shape, (-w / 2 - k, -h / 2 - k, -k), (w / 2 + k, h / 2 + k, d + k), 0.0048, faces), look_, rig, m=m, shape=placed(m, shape), relief=relief)


for x, y, size in ((-0.060, 1.095, (0.078, 0.178, 0.040)), (0.034, 1.095, (0.078, 0.178, 0.040)), (-0.142, 1.100, (0.082, 0.170, 0.044)), (0.122, 1.095, (0.086, 0.130, 0.040))):
    pouch(size, on_vest(x, y))
pouch((0.040, 0.112, 0.026), on_vest(-0.082, 1.262), flap=0.30)
pouch((0.040, 0.112, 0.026), on_vest(-0.036, 1.262), flap=0.30)
for x in (-0.115, 0.115):
    pouch((0.118, 0.150, 0.070), on_vest(x, 1.085, back=True), flap=0.46)
for x in (-1, 1):
    pouch((0.090, 0.140, 0.042), on_vest(x, 1.10, side=True), flap=0.4)
pouch((0.205, 0.330, 0.052), on_vest(0, 1.335, back=True), flap=0.26, buckle=False)
pouch((0.110, 0.034, 0.006), on_vest(0, 1.505, back=True, out_=0.020), flap=0.5, buckle=False, look=c3(0xB39A6E))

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
soft = []
for i in range(len(hose) - 1):
    a, b, c, d = hose[max(i - 1, 0)], hose[i], hose[i + 1], hose[min(i + 2, len(hose) - 1)]
    soft += [0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3) for t in (0, 0.25, 0.5, 0.75)]
add(tube(soft + [hose[-1]], 0.0068, 7), plain(c3(0x54472F), 0.7), "body", smooth=80)
add(rod(hose[-1], hose[-1] + V((-0.016, 0.026, 0.0)), 0.0085, 10, 0.006), plain(c3(0x15161A), 0.4), "body")


def radio_look(p, n, l):
    grille = (np.abs(l[:, 0]) < 0.020) & (l[:, 1] < 0.010) & (l[:, 1] > -0.028) & (l[:, 2] > 0.018) & (every(l[:, 1], 0.0052) < 0.0012)
    return np.where(grille[:, None], c3(0x050505), c3(0x1E1F21) * grain(p, 0.8)), np.full(len(p), 0.5, np.float32)


radio_m = on_vest(-0.128, 1.485, out_=0.026, turn=-24)
add(join(box((0.056, 0.084, 0.032), (0, 0, 0.012), 0.008, 1), box((0.012, 0.016, 0.014), (0.016, 0.046, 0.010), 0.003, 1)), radio_look, "body", m=radio_m)
cord = [radio_m @ V(p) for p in ((0, -0.040, 0.010), (0.006, -0.070, 0.012), (0.002, -0.10, 0.006), (-0.02, -0.12, -0.006))]
add(tube(cord, 0.0038, 6), plain(BLACK, 0.6), "body", smooth=80)
holster_m = on_vest(0.128, 1.225, out_=0.026, turn=28)
pouch((0.070, 0.130, 0.034), holster_m, flap=0.30, look=c3(0x6B5539))
gun = join(slab([(-0.016, 0.0), (0.014, 0.0), (0.024, 0.070), (-0.012, 0.074)], 0.013, 0.004, 1), slab([(-0.022, -0.020), (0.022, -0.020), (0.024, 0.006), (-0.022, 0.006)], 0.014, 0.003, 1))
add(gun, lambda p, n, l: (BLACK * grain(p) * (1 - 0.5 * ((every(l[:, 1], 0.004) < 0.0008) & (l[:, 1] > 0.012)))[:, None], np.full(len(p), 0.42, np.float32)), "body", m=holster_m @ Matrix.Translation(V((-0.004, 0.070, 0.016))) @ rot("y", 90))

write_character(out, "marine_desert", skins, SHOULDER, NECK, SIZE)
