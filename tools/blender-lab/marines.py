"""The six marines of the squad: a man and a woman, each one light, medium and heavy.

Everything is modeled and painted once over the body of the marine of the game. `Body` then gives each one its
size, its joints and its face when the file is written, so a garment, a pouch or a helmet fits all six and the
cloth is only draped once. The heads come from `anatomy/`: to try another one, change `Head` or a row of `PEOPLE`.

    blender -b --factory-startup -P tools/blender-lab/marines.py -- FOLDER man|woman light|medium|heavy [texture size]"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from wear import *

args = sys.argv[sys.argv.index("--") + 1 :]
WHO, BUILD = args[1], args[2]
SIZE = int(args[3]) if len(args) > 3 else 1024
sys.argv = sys.argv[: sys.argv.index("--") + 2]
out = start()
MAN, HEAVY, LIGHT = WHO == "man", BUILD == "heavy", BUILD == "light"
SHOULDER, NECK = (0.21037, 0.53293, -0.02539), (0.0, 0.65876, -0.00202)  # those of marine.chr
ELBOW, WRIST = SHOULDER[0] + UPPER_ARM, SHOULDER[0] + UPPER_ARM + FOREARM
Y, Z, THROAT = HIP + SHOULDER[1], SHOULDER[2], HIP + NECK[1]
F = frames(SHOULDER, NECK)
T, S, H = F[LT], F[LS], F[HEAD]

# --- Who is who. The face is a seed; the tone, the lips, the hair and the eyes are colors
PEOPLE = {
    ("man", "light"): dict(seed=11, tone=0xA9846E, lips=0x9A6656, hair=0x33251A, iris=0x5B4A30, beard=0.55),
    ("man", "medium"): dict(seed=23, tone=0x674B3C, lips=0x6A3F36, hair=0x15100D, iris=0x2E1B10, beard=0.45),
    ("man", "heavy"): dict(seed=37, tone=0xB6917E, lips=0xA36A5C, hair=0x4A3421, iris=0x4B5B62, beard=0.85),
    ("woman", "light"): dict(seed=41, tone=0xBB927F, lips=0xA85F57, hair=0x4A2616, iris=0x51603F, beard=0.0),
    ("woman", "medium"): dict(seed=53, tone=0x735242, lips=0x7E443C, hair=0x14100E, iris=0x2C1A10, beard=0.0),
    ("woman", "heavy"): dict(seed=67, tone=0xAC8B73, lips=0x9C5C50, hair=0x19130F, iris=0x35241A, beard=0.0),
}
ME = PEOPLE[WHO, BUILD]
GIRTH = {"light": 0.94, "medium": 1.0, "heavy": 1.10}[BUILD]  # of the trunk
LIMB = {"light": 0.93, "medium": 1.0, "heavy": 1.10}[BUILD]  # of arms and legs


def curve(x, *points):
    xs, ys = zip(*points)
    return np.interp(x, xs, ys).astype(np.float32)


class Body:
    """Takes the points of the shared marine to those of this one."""

    def __init__(self):
        if MAN:
            self.shoulder, self.neck, self.head = (SHOULDER[0] + {"light": -0.006, "medium": 0, "heavy": 0.008}[BUILD], *SHOULDER[1:]), NECK, 1.0
        else:  # the joints of scientist_f.chr, a little wider for the heavy one
            self.shoulder, self.neck, self.head = (0.17213 + {"light": 0, "medium": 0.004, "heavy": 0.010}[BUILD], 0.45676, -0.06052), (0.0, 0.56481, -0.06393), 0.94
        rng = np.random.default_rng(ME["seed"])
        self.face = dict(zip(("jaw", "long", "nose", "tip", "cheek", "brow", "lips", "chin", "bridge"), rng.uniform(-1, 1, 9)))

    def features(self, q):
        """Faces of the same head: `q` is measured from the eyes, which do not move."""
        k, g = self.face, lambda *r: np.exp(-sum(((q[:, a] * (1 if s else 1) - at) / wide) ** 2 for a, at, wide, s in r))
        x, y, z = q.T
        front = step(z, -0.10, -0.03)
        ax = np.abs(x)
        eyes = 1 - np.exp(-(((ax - 0.032) / 0.020) ** 2) - ((y / 0.014) ** 2))
        nose = np.exp(-((ax / 0.022) ** 2) - (((y + 0.032) / 0.020) ** 2)) * step(z, -0.02, 0.01)
        low = step(-y, 0.030, 0.095) * (1 - step(-y, 0.125, 0.165))
        o = np.zeros_like(q)
        o[:, 0] += x * (0.070 * k["jaw"] * low * front + 0.045 * k["cheek"] * np.exp(-(((y + 0.030) / 0.028) ** 2)) * front * eyes + 0.16 * k["nose"] * nose)
        o[:, 1] += y * 0.055 * k["long"] * low * front - 0.0028 * k["tip"] * nose
        o[:, 2] += 0.0032 * k["tip"] * nose + 0.0028 * k["brow"] * np.exp(-(((y - 0.020) / 0.011) ** 2) - ((ax / 0.055) ** 2)) * front
        o[:, 2] += 0.0016 * k["lips"] * np.exp(-(((y + 0.071) / 0.012) ** 2) - ((ax / 0.026) ** 2)) * front + 0.0042 * k["chin"] * np.exp(-(((y + 0.108) / 0.017) ** 2) - ((ax / 0.028) ** 2)) * front
        o[:, 2] += 0.0022 * k["bridge"] * np.exp(-((ax / 0.009) ** 2) - (((y + 0.006) / 0.016) ** 2)) * front
        return q + o

    def __call__(self, p):
        p = np.asarray(p, np.float32)
        side = np.where(p[:, 0] < 0, -1, 1).astype(np.float32)
        a, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        # Trunk: its height goes from the hips to the shoulders, and each height has its width
        sh, tall = self.shoulder, HIP + self.shoulder[1]
        high = curve(y, (HIP, HIP), (Y, tall), (THROAT, HIP + self.neck[1]), (2.2, HIP + self.neck[1] + (2.2 - THROAT)))
        lean = curve(y, (HIP, 0), (Y, sh[2] - Z), (THROAT, self.neck[2] - NECK[2]))
        if MAN:
            wide, deep = curve(y, (0.90, 1.0), (1.08, 1.0), (1.35, 1.0)), 1.0
        else:
            wide = curve(y, (0.88, 0.97), (0.96, 0.95), (1.09, 0.83), (1.20, 0.84), (1.33, 0.865), (Y, 0.835))
            deep = curve(y, (0.88, 0.97), (0.96, 0.95), (1.09, 0.84), (1.24, 0.92), (1.32, 0.95), (Y, 0.90))
        fat = curve(y, (0.86, 1.0), (1.0, GIRTH), (1.35, GIRTH), (1.50, 1 + (GIRTH - 1) * 0.6), (1.58, 1.0)) if GIRTH > 1 else curve(y, (0.86, 1.0), (1.05, GIRTH), (1.35, GIRTH), (1.50, 1.0))
        trunk = np.stack([a * wide * fat, high, (z + 0.012) * deep * fat - 0.012 + lean], 1)
        # Arms: around their bone, at the same distance from the shoulder
        thick = LIMB * (1.0 if MAN else 0.86)
        palm = step(a, WRIST - 0.05, WRIST + 0.01)
        thick = thick + ((1.0 if MAN else 0.90) - thick) * palm
        arm = np.stack([a - SHOULDER[0] + sh[0], tall + (y - Y) * thick, sh[2] + (z - Z) * thick], 1)
        k = (step(a, 0.135, 0.262) * step(y, 1.22, 1.33))[:, None]
        top = trunk * (1 - k) + arm * k
        # Head: the same in another size, with its own features
        q = np.stack([p[:, 0], y, z], 1) - EYES
        q = self.features(q) + EYES
        crown = (q - A(0, THROAT, NECK[2])) * self.head + A(0, HIP + self.neck[1], self.neck[2])
        crown[:, 0] *= side
        k = (step(y, 1.535, 1.605) * (a < 0.20))[:, None]
        top = top * (1 - k) + crown * k
        # Legs: around their bones, with the soles where they were
        leg = np.stack([a, y, z], 1)
        l = leg @ TI[:3, :3].T + TI[:3, 3]
        girth = LIMB * (1.0 if MAN else 0.91)
        girth = girth + ((1.0 if MAN else 0.93) - girth) * step(-y, -0.33, -0.22)
        l[:, 0] *= girth
        l[:, 2] *= girth
        leg = l @ TM[:3, :3].T + TM[:3, 3]
        leg[:, 0] = np.maximum(leg[:, 0], 0) * (a > 1e-5) + 0 * a
        k = step(y, 0.80, 0.98)[:, None]
        done = leg * (1 - k) + top * k
        done[:, 0] *= side
        return done.astype(np.float32)


TM, TI = np.array(T, np.float32), np.array(T.inverted(), np.float32)
EYES = A(0, HIP + NECK[1] + (0.1370 if MAN else 0.1330), NECK[2] + (0.0745 if MAN else 0.0790))

# --- Cloths and materials. Nothing worn has the hue of skin: the game changes the tone of the skin by it
BASE, PALE, MOSS, DEEP = c3(0x596054), c3(0x747A6C), c3(0x414A40), c3(0x282E2B)
WEB, PACK, STRAP = c3(0x474E47), c3(0x3C433D), c3(0x343A36)
ARMOR, EDGE, BLACK, STEEL = c3(0x4C544E), c3(0x8D9490), c3(0x1A1B1D), c3(0x4A4D50)
MARK = c3(0x89928E)
GRIT = c3(0x6E7268)


def dirt(c, p, k=1.0):
    low = np.clip((0.50 - p[:, 1]) / 0.5, 0, 1)[:, None] * 0.38 + np.clip(noise3(p, 5, 2), 0, 1)[:, None] * 0.10
    return c + (GRIT - c) * np.clip(low * k, 0, 0.6)


def camo(p, n, size=0.0070):
    """Broken blots with stepped edges, longer to the sides than up."""
    axis = np.abs(n).argmax(1)
    q = np.floor(p / size) * size
    deep = np.floor(p / 0.06) * 0.06
    rows = np.arange(len(p))
    q[rows, axis] = deep[rows, axis]
    q = q * A(1.0, 1.9, 1.0)
    a, b, c, d = (noise3(q + k, s, 2) for k, s in ((5.1, 11), (19.7, 15), (43.3, 21), (77.9, 44)))
    out_ = np.broadcast_to(BASE, p.shape).copy()
    out_[a + d * 0.30 > 0.17] = PALE
    out_[b + d * 0.35 > 0.16] = MOSS
    out_[c + d * 0.40 > 0.36] = DEEP
    return out_


def cloth(p, n, l):
    return dirt(camo(p, n) * grain(p), p), np.full(len(p), 0.90, np.float32)


def plain(color, rough=0.85, k=1.0):
    return lambda p, n, l: (dirt(color * grain(p, k), p, 0.6), np.full(len(p), rough, np.float32))


def painted(edge, mark=None):
    """Painted armor: worn at its edges, scratched, with a mark. `edge(l)` is the distance to its rim."""

    def f(p, n, l):
        d = edge(l)
        c = ARMOR * grain(p, 0.6) * (1 + noise3(l, 11, 2)[:, None] * 0.10)
        c = np.where((mark(l) & (noise3(l, 210, 2) > -0.24))[:, None], MARK * grain(p, 0.7), c) if mark is not None else c
        worn = np.clip((0.0042 + noise3(l, 90, 2) * 0.0050 - d) / 0.0022, 0, 1)
        scratch = np.clip(noise3(l * A(1, 7, 1), 26, 2) - 0.36, 0, 1) * 1.6
        c = c + (EDGE - c) * np.clip(worn * 0.36 + scratch * 0.45, 0, 0.5)[:, None]
        c = c * (1 - 0.45 * line(d - 0.0085, 0.0011))[:, None]
        return dirt(c, p, 0.6), (0.62 - 0.16 * worn).astype(np.float32)

    return f


# --- Jacket
body = blend(0.07, ball((0, 1.33, -0.012), (0.176, 0.225, 0.126)), ball((0, 1.08, 0.0), (0.166, 0.21, 0.124)), brick((0, 0.900, 0.000), (0.188, 0.18, 0.138), 0.10),
    both(limb((0.04, 1.500, -0.020), (SHOULDER[0], Y - 0.006, Z), 0.052, 0.070)))
sleeve = both(blend(0.03, limb((0.17, Y - 0.010, Z), (0.48, Y - 0.004, Z), 0.071, 0.058), limb((0.48, Y - 0.004, Z), (0.735, Y, Z), 0.058, 0.043)))
under = blend(0.05, ball((0, 1.33, -0.012), (0.150, 0.20, 0.104)), ball((0, 1.08, 0.0), (0.140, 0.20, 0.104)), brick((0, 0.900, 0.000), (0.162, 0.16, 0.112), 0.09),
    both(limb((0.04, 1.490, -0.020), (SHOULDER[0], Y - 0.004, Z), 0.040, 0.052)), both(limb((0.17, Y, Z), (0.48, Y, Z), 0.052, 0.042)), both(limb((0.48, Y, Z), (0.80, Y, Z), 0.042, 0.029)))
trim = lambda p: np.maximum(np.maximum(blend(0.05, body, sleeve)(p), 0.855 - p[:, 1]), arm_x(p) - 0.742)
jacket_bm, jacket_fine = drape(trim, under, (-0.77, 0.83, -0.20), (0.77, 1.63, 0.20), 3900, slack=lambda p: np.where((arm_x(p) > 0.21)[:, None], A(0.14, 0.03, 0.03), A(0.03, 0.10, 0.03)),
    pin=lambda p: np.maximum.reduce([step(arm_x(p), 0.715, 0.735), step(p[:, 1], 1.525, 1.545), 0.25 * step(-p[:, 1], -0.885, -0.865)]),
    open_=lambda p: (arm_x(p) > 0.7395) | (p[:, 1] < 0.8575) | ((p[:, 1] > 1.535) & (arm_x(p) < 0.075)))
around_arm = lambda p: np.arctan2(p[:, 2] - Z, p[:, 1] - Y) * 0.066 - 0.055  # 0 on the outside of a hanging arm, a little ahead
BARS = {"light": 1, "medium": 2, "heavy": 3}[BUILD]


def jacket_look(p, n, l):
    c, r = cloth(p, n, l)
    x, y, z = arm_x(p), p[:, 1], p[:, 2]
    a, on = around_arm(p), y > 1.3
    c = c * (1 - 0.40 * line(x - 0.690, 0.0012) * on)[:, None]
    elbow = on & (np.abs(x - ELBOW) < 0.050) & (z < Z - 0.006)
    c = np.where(elbow[:, None], c * 0.72, c)
    # The unit on one shoulder, the rank on the other: both are inventions
    u, v = (x - 0.318) / 0.030, a / 0.027
    badge = on & (np.maximum(np.abs(u), np.abs(v)) < 1) & (np.abs(u) + np.abs(v) < 1.5) & (p[:, 0] > 0)
    peak = (u < 0.62) & (np.abs(v) < 0.34 + u * 0.55) & (u > -0.55)
    c = np.where(badge[:, None], np.where(peak[:, None], MARK, DEEP) * grain(p), c)
    k = (x - 0.300 + np.abs(a) * 0.62) / 0.0130
    bars = on & (p[:, 0] < 0) & (np.abs(a) < 0.024) & (k > 0) & (k < BARS) & (k % 1 < 0.55)
    c = np.where(bars[:, None], MARK * grain(p), c)
    c = c * (1 - 0.55 * line(p[:, 0], 0.0016) * (z > 0) * (y < 1.52))[:, None]
    c = c * (1 - 0.30 * stitch(p[:, 0], y - 0.878))[:, None]
    return c, r


def jacket_relief(p, l):
    x, y, z = arm_x(p), p[:, 1], p[:, 2]
    on = y > 1.3
    patch = on & (np.abs(x - 0.318) < 0.031) & (np.abs(around_arm(p)) < 0.028) & (p[:, 0] > 0)
    elbow = on & (np.abs(x - ELBOW) < 0.050) & (z < Z - 0.006)
    return weave(p) + patch * 0.0011 + elbow * 0.0010 - line(p[:, 0], 0.0016) * (z > 0) * (y < 1.52) * 0.0016 - line(y - 0.878, 0.0012) * 0.0006


add(jacket_bm, jacket_look, "jacket", layer=0, fine=jacket_fine, relief=jacket_relief)
throat = blend(0.02, limb((0, 1.500, -0.020), (0, 1.590, -0.018), 0.086, 0.070))


def collar(p):
    d = np.maximum(np.maximum(throat(p), -(throat(p) + 0.007)), p[:, 1] - 1.590 + p[:, 2] * 0.35)
    d = np.maximum(d, 1.505 - p[:, 1])
    return np.maximum(d, -(limb((0, 1.50, 0.060), (0, 1.66, 0.100), 0.012, 0.050)(p)))


add(mesh(collar, (-0.11, 1.48, -0.13), (0.11, 1.64, 0.10), 0.0035, 380), cloth, "body", layer=0, shape=collar, relief=lambda p, l: weave(p))

# --- Trousers, in the axes of each leg
in_leg = lambda p: p @ TI[:3, :3].T + TI[:3, 3]


def leg(big, pocket):
    def f(p):
        q = in_leg(p)
        d = blend(0.05, limb((0.0, -0.02, -0.004), (0, -0.42, 0.004), 0.088 + big, 0.068 + big), limb((0, -0.42, 0.002), (0, -0.735, -0.020), 0.068 + big, 0.060 + big), ball((0.0, -0.05, -0.040), (0.080 + big, 0.11, 0.070 + big)))(q)
        if pocket:
            d = blend(0.014, lambda _: d, lambda _: brick((0.088, -0.250, 0.002), (0.014, 0.088, 0.074), 0.010)(q))(q)
        return np.maximum(d, -0.725 - q[:, 1])

    return f


left_leg = leg(0.006, True)
hips_ = lambda big: blend(0.06, ball((0, 0.930, 0.0), (0.150 + big, 0.105, 0.100 + big)), both(ball((0.07, 0.880, -0.036), (0.076 + big, 0.085, 0.064 + big))))
trousers = blend(0.045, hips_(0.006), both(left_leg))
trousers_bm, trousers_fine = drape(trousers, blend(0.03, hips_(-0.012), both(leg(-0.014, False))), (-0.29, 0.17, -0.19), (0.29, 1.05, 0.18), 3500, slack=lambda p: A(0.03, 0.12, 0.03) + 0 * p,
    pin=lambda p: np.maximum(step(p[:, 1], 0.955, 0.975), step(-p[:, 1], -0.215, -0.200)),
    open_=lambda p: (p[:, 1] > 1.0) | (np.where(p[:, 0] > 0, in_leg(p)[:, 1], in_leg(p * A(-1, 1, 1))[:, 1]) < -0.722))


def trousers_look(p, n, l):
    c, r = cloth(p, n, l)
    q = in_leg(np.abs(p) * A(1, 0, 0) + p * A(0, 1, 1))
    c = c * (1 - 0.35 * stitch(q[:, 1], q[:, 2] + 0.004) * (q[:, 0] > 0))[:, None]
    knee = (np.abs(q[:, 1] + 0.42) < 0.085) & (q[:, 2] > 0.020)
    c = np.where(knee[:, None], c * 0.74, c)
    flap = (q[:, 0] > 0.05) & (np.abs(q[:, 1] + 0.186) < 0.026) & (np.abs(q[:, 2]) < 0.076)
    return c * (1 - 0.30 * flap * line(q[:, 1] + 0.209, 0.0020))[:, None], r


def trousers_relief(p, l):
    q = in_leg(np.abs(p) * A(1, 0, 0) + p * A(0, 1, 1))
    flap = (q[:, 0] > 0.05) & (np.abs(q[:, 1] + 0.186) < 0.024) & (np.abs(q[:, 2]) < 0.076)
    knee = (np.abs(q[:, 1] + 0.42) < 0.085) & (q[:, 2] > 0.020)
    return weave(p) + flap * 0.0016 + knee * 0.0010


add(trousers_bm, trousers_look, "legs", layer=0, fine=trousers_fine, relief=trousers_relief)

# --- Knees and boots
if not LIGHT:
    leg_box = ((0.02, 0.05, -0.16), (0.27, 0.75, 0.15))
    for y0 in (0.055, -0.075):
        b = band(left_leg, S, y0 - 0.013, y0 + 0.013, 0.0085)
        add(mesh(b, *leg_box, 0.0050, 150), plain(STRAP), "legs", True, shape=b, relief=lambda p, l: every(p[:, 1], 0.0035) * 0.3)
    tall_pad = 0.060 if HEAVY else 0.0
    pad = carve(0.004, blend(0.012, ball((0, -0.008, 0.050), (0.063, 0.092, 0.052)), brick((0, -0.008, 0.070), (0.045, 0.066, 0.022), 0.018)), brick((0, 0, -0.10), (0.2, 0.2, 0.135)))
    pad_edge = lambda l: (1 - np.hypot(l[:, 0] / 0.056, (l[:, 1] + 0.008) / 0.086)) * 0.055
    add(mesh(pad, (-0.08, -0.12, 0.02), (0.08, 0.10, 0.12), 0.0046, 200), painted(pad_edge), "shin", True, m=S, shape=placed(S, pad), relief=lambda p, l: -line(pad_edge(l) - 0.012, 0.0012) * 0.0012)
if HEAVY:
    # A guard down the shin and a plate on the thigh
    guard = lambda p: np.maximum.reduce([np.abs(limb((0, -0.09, -0.004), (0, -0.33, -0.014), 0.081, 0.071)(p)) - 0.0045, 0.022 - p[:, 2] + np.abs(p[:, 0]) * 0.15, np.abs(p[:, 1] + 0.215) - 0.098 + np.abs(p[:, 0]) * 0.35])
    guard_edge = lambda l: np.minimum(0.098 - np.abs(l[:, 1] + 0.215) - np.abs(l[:, 0]) * 0.35, (l[:, 2] - 0.022 - np.abs(l[:, 0]) * 0.15) * 0.8)
    add(mesh(guard, (-0.10, -0.34, 0.0), (0.10, -0.09, 0.11), 0.0050, 330), painted(guard_edge), "shin", True, m=S, shape=placed(S, guard), relief=lambda p, l: -line(guard_edge(l) - 0.012, 0.0012) * 0.0012 + (np.abs(l[:, 0]) < 0.012) * 0.0015)
    plate_m = T @ rot("y", 28)
    thigh_plate = lambda p: np.maximum.reduce([np.abs(limb((0, -0.08, -0.002), (0, -0.34, 0.002), 0.112, 0.092)(p)) - 0.0050, 0.040 - p[:, 2], np.abs(p[:, 1] + 0.210) - 0.088 + np.abs(p[:, 0]) * 0.30])
    thigh_edge = lambda l: np.minimum(0.088 - np.abs(l[:, 1] + 0.210) - np.abs(l[:, 0]) * 0.30, (l[:, 2] - 0.040) * 0.8)
    stripe = lambda l: (np.abs(l[:, 1] + 0.180 + l[:, 0] * 0.5) < 0.006) | (np.abs(l[:, 1] + 0.198 + l[:, 0] * 0.5) < 0.006)
    add(mesh(thigh_plate, (-0.12, -0.34, 0.02), (0.12, -0.08, 0.14), 0.0055, 330), painted(thigh_edge, lambda l: stripe(l) & (l[:, 0] > 0)), "thigh", True, m=plate_m, shape=placed(plate_m, thigh_plate), relief=lambda p, l: -line(thigh_edge(l) - 0.012, 0.0012) * 0.0012)
boots(S, c3(0x33383A), c3(0x26292B), c3(0x1B1D1F), c3(0x4A504E), dirty=0.25, rough=0.62)

# --- Belt
waist = lambda p: np.minimum(hips_(0.012)(p), body(p) - 0.004)
belt = band(waist, Matrix.Identity(4), 0.945, 0.995, 0.010)


def belt_look(p, n, l):
    c = WEB * grain(p, 2) * (1 - 0.35 * (every(p[:, 1], 0.012) < 0.0009))[:, None]
    buckle = (np.abs(p[:, 0]) < 0.030) & (p[:, 2] > 0) & (np.abs(p[:, 1] - 0.970) < 0.018)
    return np.where(buckle[:, None], BLACK * 1.3, c), np.where(buckle, 0.4, 0.86).astype(np.float32)


add(mesh(belt, (-0.25, 0.92, -0.19), (0.25, 1.02, 0.19), 0.0052, 420), belt_look, "hips", shape=belt, relief=lambda p, l: ((np.abs(p[:, 0]) < 0.030) & (p[:, 2] > 0) & (np.abs(p[:, 1] - 0.970) < 0.018)) * 0.003)
at_belt = Stick(mesh(waist, (-0.25, 0.85, -0.19), (0.25, 1.05, 0.19), 0.009), 0.0)
dark = lambda p, n: PACK
for a in {"light": (-62, 150), "medium": (-62, 58, 150, -150), "heavy": (-62, 40, 66, 128, 180, -128)}[BUILD]:
    pouch((0.066, 0.096, 0.036), at_belt(0, 0.952, toward=a, out_=0.010), dark, tape_=STRAP, rig="hips")

# --- What the chest carries
trunk_ = blend(0.06, ball((0, 1.33, -0.012), (0.176, 0.235, 0.126)), ball((0, 1.10, 0.0), (0.172, 0.20, 0.128)), both(limb((0.055, 1.500, -0.020), (0.14, 1.490, -0.022), 0.054, 0.052)))
THICK = {"light": 0.013, "medium": 0.018, "heavy": 0.026}[BUILD]


def vest(p):
    x, y, z = arm_x(p), p[:, 1], p[:, 2]
    d = trunk_(p) - THICK - 0.0025 * noise3(p, 7, 2)
    if LIGHT:  # two plates, a band around the ribs and two straps
        plates = np.maximum.reduce([x - 0.138 + np.clip(y - 1.36, 0, 1) * 0.55, 1.105 - y, y - 1.440, 0.030 - np.abs(z)])
        ribs_ = np.maximum(1.130 - y, y - 1.235)
        straps = np.maximum(np.abs(x - 0.098) - 0.026, 1.38 - y)
        d = np.maximum(d, np.minimum(np.minimum(plates, ribs_), straps) * 0.8)
    else:
        d = np.maximum(d, (1.035 if not HEAVY else 1.020) - y)
    hole = limb((0.215, 1.395, -0.022), (0.215, 1.60, -0.022), 0.083, 0.090, (1, 1, 1.12))
    neck_ = blend(0.03, limb((0, 1.560, -0.02), (0, 1.75, 0.0), 0.088, 0.115), limb((0, 1.455, 0.18), (0, 1.62, 0.12), 0.030, 0.085))
    d = carve(0.012, lambda _: d, lambda q: hole(q * A(0, 1, 1) + np.abs(q) * A(1, 0, 0)), neck_)(p)
    return np.maximum(d, -(trunk_(p) + 0.014))


def webbing(p):
    y, z = p[:, 1], p[:, 2]
    around = np.arctan2(p[:, 0], np.abs(z) + 0.05) * 0.19
    field = (y > 1.045) & (y < 1.375)
    row = field & (((y - 1.045) / 0.038) % 1 < 0.64)
    return row, line(every(around, 0.0385), 0.0012) * row


def vest_look(p, n, l):
    row, seam = webbing(p)
    c = np.where(row[:, None], WEB * grain(p, 2.2), PACK * grain(p))
    c = c * (1 - 0.10 * (row & (every(p[:, 1], 0.0028) < 0.0006)))[:, None] * (1 - 0.55 * seam)[:, None]
    return dirt(c, p, 0.5), np.full(len(p), 0.88, np.float32)


def vest_relief(p, l):
    row, seam = webbing(p)
    return weave(p) * 1.5 + row * 0.0019 - seam * 0.0017


add(mesh(vest, (-0.25, 1.0, -0.21), (0.25, 1.60, 0.21), 0.0054, 1700 if LIGHT else 2200), vest_look, "body", shape=vest, relief=vest_relief)
on_vest = Stick(mesh(trunk_, (-0.24, 0.95, -0.2), (0.24, 1.6, 0.2), 0.008))
off = THICK
hug = on_vest.tree


def on_it(p, lift):
    at, n, _, _ = hug.find_nearest(V(p))
    return at + n * lift


own = lambda p, n: camo(p, n)
ribs = lambda p, l: every(p[:, 1] + p[:, 0] * 0.5, 0.0048) * 0.35
stripe_ = lambda p, n, l: (WEB * grain(p, 2.2) * (1 - 0.35 * (every(p[:, 1] + p[:, 0] * 0.5, 0.0048) < 0.0009))[:, None] * 0.92, np.full(len(p), 0.86, np.float32))
magazines = {"light": (-0.078, 0.0, 0.078), "medium": (-0.128, -0.046, 0.036, 0.118), "heavy": (-0.132, -0.050, 0.032, 0.114)}[BUILD]
for x in magazines:
    pouch((0.074, 0.150 if LIGHT else 0.165, 0.036 if LIGHT else 0.042), on_vest(x, 1.150 if LIGHT else 1.105, out_=off), own, tape_=STRAP, flap=0.36)
if not LIGHT:
    for x in (-1, 1):
        pouch((0.090, 0.130, 0.044), on_vest(x, 1.10, side=True, out_=off), own, tape_=STRAP, flap=0.4)
if HEAVY:
    # Plates of the chest and the back, and the guard of the throat
    for back in (False, True):
        chest_m = on_vest(0, 1.315, back=back, out_=off - 0.002)
        outline = lambda x, y: np.maximum.reduce([np.abs(x) - 0.128 + np.clip(y - 0.02, 0, 1) * 0.55, np.abs(y) - 0.082, (np.abs(x) + np.abs(y)) * 0.707 - 0.128])
        plate_ = lambda p: np.maximum(outline(p[:, 0], p[:, 1]), np.abs(p[:, 2] + (p[:, 0] ** 2) * 3.2 - 0.004) - 0.0110) - 0.002
        number = lambda l: (np.abs(l[:, 1] - 0.036) < 0.0055) & (np.abs(np.abs(l[:, 0]) - 0.060) < 0.026)
        add(mesh(plate_, (-0.15, -0.10, -0.09), (0.15, 0.10, 0.04), 0.0058, 420), painted(lambda l: -outline(l[:, 0], l[:, 1]), number), "body", m=chest_m, shape=placed(chest_m, plate_),
            relief=lambda p, l: -line(outline(l[:, 0], l[:, 1]) + 0.014, 0.0013) * 0.0014)
    gorget = lambda p: np.maximum.reduce([np.abs(throat(p) - 0.022) - 0.0055, 1.500 - p[:, 1], p[:, 1] - 1.578 + np.clip(p[:, 2], -1, 0.05) * 0.45 + 0.0, 0.055 - np.hypot(p[:, 0], np.clip(p[:, 2], 0, 1))])
    add(mesh(gorget, (-0.13, 1.48, -0.16), (0.13, 1.62, 0.13), 0.0048, 420), painted(lambda l: 1.578 - np.clip(l[:, 2], -1, 0.05) * 0.45 - l[:, 1]), "body", shape=gorget)
    # Shoulders and forearms
    dome = lambda p: np.maximum.reduce([np.abs(limb((0.200, Y - 0.002, Z), (0.350, Y - 0.006, Z), 0.092, 0.080)(p)) - 0.0050, Y - 0.026 - p[:, 1], np.abs(p[:, 0] - 0.284) - 0.074 + np.abs(p[:, 2] - Z) * 0.28])
    dome_edge = lambda l: np.minimum(0.074 - np.abs(np.abs(l[:, 0]) - 0.284) - np.abs(l[:, 2] - Z) * 0.28, l[:, 1] - Y + 0.026)
    add(mesh(dome, (0.17, 1.40, -0.14), (0.38, 1.57, 0.09), 0.0052, 420), painted(dome_edge, lambda l: np.abs(np.abs(l[:, 0]) - 0.322) < 0.007), "arm", True, shape=dome, relief=lambda p, l: -line(dome_edge(l) - 0.012, 0.0012) * 0.0012)
    cuff = lambda p: np.maximum.reduce([np.abs(limb((0.52, Y, Z), (0.74, Y, Z), 0.071, 0.058)(p)) - 0.0042, Y - 0.012 - p[:, 1], np.abs(p[:, 0] - 0.640) - 0.066 + np.abs(p[:, 2] - Z) * 0.25])
    cuff_edge = lambda l: np.minimum(0.066 - np.abs(np.abs(l[:, 0]) - 0.640) - np.abs(l[:, 2] - Z) * 0.25, l[:, 1] - Y + 0.012)
    add(mesh(cuff, (0.55, 1.42, -0.12), (0.73, 1.54, 0.06), 0.0050, 260), painted(cuff_edge), "arm", True, shape=cuff, relief=lambda p, l: -line(cuff_edge(l) - 0.012, 0.0012) * 0.0012)

# What the back carries
if LIGHT:
    pouch((0.150, 0.200, 0.036), on_vest(0, 1.270, back=True, out_=off), own, flap=0.30, tape_=STRAP)
elif not HEAVY:
    pouch((0.215, 0.300, 0.072), on_vest(0, 1.300, back=True, out_=off), own, flap=0.28, tape_=STRAP)
    pouch((0.150, 0.110, 0.038), on_vest(0, 1.235, back=True, out_=off + 0.070), own, flap=0.4)
else:
    pack_m = on_vest(0, 1.235, back=True, out_=off + 0.006)
    pouch((0.265, 0.360, 0.105), pack_m, own, flap=0.26, tape_=STRAP)
    pouch((0.180, 0.150, 0.042), pack_m @ Matrix.Translation(V((0, -0.070, 0.104))), own, flap=0.38, tape_=STRAP)
    for s in (-1, 1):
        pouch((0.070, 0.200, 0.060), pack_m @ Matrix.Translation(V((s * 0.150, -0.050, 0.020))), dark, flap=0.3)
    roll = rod((-0.150, 0.0, 0.0), (0.150, 0.0, 0.0), 0.048, 14)
    add(roll, lambda p, n, l: (dirt(c3(0x4E554B) * grain(p) * (1 - 0.6 * (np.abs(np.abs(l[:, 0]) - 0.085) < 0.010))[:, None], p, 0.5), np.full(len(p), 0.9, np.float32)), "body", m=pack_m @ Matrix.Translation(V((0, 0.215, 0.050))))

# Straps over the shoulders, radio, and the tube to drink
if not LIGHT:
    up = off + 0.005
    harness = [on_it(p, up) for p in ((0.128, 1.235, 0.13), (0.112, 1.33, 0.14), (0.100, 1.42, 0.13), (0.098, 1.50, 0.08), (0.098, 1.555, 0.02), (0.096, 1.555, -0.05), (0.092, 1.49, -0.11))]
    outward_ = lambda p: V((p.x, (p.y - 1.33) * 0.8, p.z))
    if not HEAVY:
        add(ribbon(harness, 0.040, 0.005, outward_), stripe_, "body", True, relief=ribs)
        chest = [on_it(p, up + 0.004) for p in ((0.105, 1.405, 0.13), (0.05, 1.402, 0.14), (0, 1.400, 0.14))]
        add(ribbon(chest + [V((-p.x, p.y, p.z)) for p in chest[-2::-1]], 0.022, 0.004, outward_), stripe_, "body", relief=ribs)
        pouch((0.044, 0.108, 0.026), on_vest(-0.070, 1.262, out_=off), own, tape_=STRAP, flap=0.30)
        pouch((0.092, 0.080, 0.022), on_vest(0.062, 1.285, out_=off), own, flap=0.40)
    hose = [on_it(p, off + 0.014) for p in ((0.075, 1.47, -0.11), (0.080, 1.555, -0.03), (0.082, 1.53, 0.05), (0.090, 1.45, 0.12), (0.092, 1.375, 0.14))]
    add(tube(curve_(hose), 0.0068, 7), plain(STRAP, 0.7), "body", smooth=80)


def radio_look(p, n, l):
    grille = (np.abs(l[:, 0]) < 0.020) & (l[:, 1] < 0.010) & (l[:, 1] > -0.028) & (l[:, 2] > 0.018) & (every(l[:, 1], 0.0052) < 0.0012)
    lamp = np.hypot(l[:, 0] - 0.014, l[:, 1] - 0.024) < 0.003
    return np.where(lamp[:, None], c3(0x5FB7A0), np.where(grille[:, None], c3(0x050505), c3(0x1E1F21) * grain(p, 0.8))), np.full(len(p), 0.5, np.float32)


radio_m = on_vest(-0.110, 1.395 if HEAVY else 1.420, out_=off + (0.014 if HEAVY else 0.008), turn=-10)
add(join(box((0.052, 0.080, 0.030), (0, 0, 0.012), 0.008, 1), rod((0.016, 0.036, 0.010), (0.016, 0.110, 0.006), 0.0045, 7, 0.003)), radio_look, "body", m=radio_m)

# --- Gloves
wrist_m = Matrix.Translation(V((WRIST, Y, Z))) @ bone((ELBOW, Y, Z), (WRIST, Y, Z), (0, -1, 0)).to_3x3().to_4x4()
grip = mirrored(hand((24, 46, 34), 3, (30, 38, 20), 3))
glove = lambda p: blend(0.010, lambda q: grip(q) - 0.0022, limb((0, 0.080, 0), (0, 0.0, 0), 0.0365, 0.031, (1.10, 1, 0.88)))(p)
knuckles = lambda l: (np.abs(l[:, 1] + 0.088) < 0.013) & (l[:, 2] < -0.008) & (every(l[:, 0] + 0.0005, 0.0205) > 0.0025)


def glove_look(p, n, l):
    y = l[:, 1]
    c = c3(0x3A403D) * grain(p, 1.6)
    palm = ((n @ np.array(wrist_m.to_3x3(), np.float32))[:, 2] > 0.35) & (y < 0.0)
    c = np.where(palm[:, None], c3(0x25292A) * grain(p), c)
    c = np.where(knuckles(l)[:, None], c3(0x1B1C1E), c)
    return np.where((np.abs(y - 0.022) < 0.011)[:, None], STRAP * grain(p), c), np.where(knuckles(l), 0.5, 0.84).astype(np.float32)


add(mesh(lambda p: np.maximum(glove(p), p[:, 1] - 0.075), (-0.09, -0.21, -0.06), (0.09, 0.09, 0.10), 0.0030, 1450), glove_look, "hand", True, m=wrist_m, shape=placed(wrist_m, glove), dense=1.1,
    relief=lambda p, l: knuckles(l) * 0.0022 + (np.abs(l[:, 1] - 0.022) < 0.011) * 0.0016 + weave(p))

# --- Head and hair
head = Head("male" if MAN else "female", EYES, 1.0 if MAN else 1.03)
TONE, HAIR = c3(ME["tone"]), c3(ME["hair"])
skin = head.look(TONE, c3(ME["lips"]), HAIR * 0.8, crop=HAIR * 0.9 if MAN else None, stubble=ME["beard"], thick=0.0042 if MAN else 0.0030, lash=0.0 if MAN else 0.45)
BUN = A(0, -0.066, -0.170)
region = lambda q: np.minimum(np.maximum(q[:, 1] - 0.056 + np.abs(q[:, 0]) * 0.10, -0.052 - q[:, 2] - np.clip(0.01 - q[:, 1], 0, 0.1) * 0.75), q[:, 1] + 0.080 + np.clip(-0.10 - q[:, 2], -0.05, 0.05) * 0.2)
ear = lambda q: np.hypot(q[:, 1] + 0.022, q[:, 2] + 0.082) - 0.037


def strands(q):
    """Hair combed back to the knot: noise that is long along it."""
    d = q - BUN
    turn, far = np.arctan2(d[:, 0], d[:, 1]), np.linalg.norm(d, axis=1)
    ring = np.stack([np.cos(turn) * 2.2, np.sin(turn) * 2.2, far * 1.6], 1)
    return noise3(ring, 26, 2) * 0.6 + noise3(ring, 90, 1) * 0.5


def face_look(p, n, l):
    c, r = skin(p, n, l)
    if MAN:
        return c, r
    q = (p - head.at) / head.size
    k = np.clip((region(q) + 0.004 + strands(q) * 0.004) / 0.007, 0, 1) * np.clip(ear(q) / 0.006, 0, 1)
    return c + (HAIR * (1 + 0.4 * strands(q))[:, None] - c) * k[:, None], r


head.dress(4300, face_look, c3(ME["iris"]), dense=3.0)
if not MAN:

    def hair(p):
        q = (p - head.at) / head.size
        k = np.minimum(step(region(q), 0.0, 0.020), step(ear(q), -0.002, 0.014))
        knot = ball(BUN, (0.034, 0.028, 0.024))(q) - 0.0018 * strands(q)
        # Pressed by what she wears on the head
        k = k * (1 - 0.75 * step((np.c_[p, np.ones(len(p))] @ np.array(H.inverted()).T)[:, 1], 0.165, 0.180))
        return np.minimum(head.near(p) + 0.0035 - 0.0085 * k - 0.0010 * strands(q) * k, knot)

    def hair_look(p, n, l):
        s = strands((p - head.at) / head.size)
        return HAIR * (1.0 + 0.75 * s)[:, None], np.clip(0.46 - s * 0.10, 0.3, 0.6).astype(np.float32)

    where = lambda a: tuple(A(*a) * head.size + EYES)
    hair_bm = mesh(hair, where((-0.10, -0.105, -0.215)), where((0.10, 0.125, 0.02)), 0.0040)
    hv, ht = arrays(hair_bm)
    buried = head.near(hv) < -0.0015
    bmesh.ops.delete(hair_bm, geom=[f for f in hair_bm.faces if all(buried[x.index] for x in f.verts)], context="FACES")
    add(reduce(hair_bm, 1100), hair_look, "head", fine=Fine(hv, ht, fold=0.002, strength=0.3, soft=10), relief=lambda p, l: strands((p - head.at) / head.size) * 0.0007)

# --- Helmet, or cap: the axes of the head start at the neck
crown = blend(0.03, ball((0, 0.172, -0.012), (0.1200, 0.124, 0.142)), ball((0, 0.150, -0.030), (0.122, 0.100, 0.128)))
tree = BVHTree.FromPolygons([tuple(H.inverted() @ V(p)) for p in head.v.tolist()], head.t.tolist())


def on_face(p, lift=0.0025):
    at, n, _, _ = tree.find_nearest(V(p))
    return at + n * lift


RIM = {"light": [0.150, 0.150, 0.150, 0.150, 0.150, 0.150], "medium": [0.086, 0.100, 0.150, 0.164, 0.173, 0.176], "heavy": [0.076, 0.076, 0.080, 0.138, 0.166, 0.170]}[BUILD]
rim_at = lambda z: np.interp(z, [-0.16, -0.05, 0.030, 0.075, 0.105, 0.14], RIM).astype(np.float32)
swell = 0.007 if HEAVY else 0.0


def helmet(l):
    d = np.maximum(crown(l) - swell, (rim_at(l[:, 2]) - l[:, 1]) * 0.75)
    return np.maximum(d, -(crown(l) + 0.013))


def helmet_look(p, n, l):
    x, y, z = l.T
    if HEAVY:
        c, r = painted(lambda q: (q[:, 1] - rim_at(q[:, 2])) * 0.8, lambda q: (np.abs(np.abs(q[:, 0]) - 0.030) < 0.0055) & (q[:, 1] > 0.2) & (q[:, 2] < 0.05))(p, n, l)
    else:
        c, r = cloth(p, n, l)
        seam = np.maximum(line(np.abs(x) - 0.062, 0.0012), line(z + 0.02, 0.0012) * (np.abs(x) > 0.062)) * (y > 0.206)
        c = np.where((y < rim_at(z) + 0.006)[:, None], STRAP * grain(p), c) * (1 - 0.40 * seam)[:, None]
    return np.where((crown(l) < -0.006)[:, None], c3(0x1E2122), c), r


if LIGHT:
    # A soft cap with its peak
    low = lambda l: 0.166 - np.clip(-l[:, 2], 0, 0.2) * 0.10
    def cap(l):
        r = np.hypot(l[:, 0] / 0.0905, (l[:, 2] + 0.006) / 0.1130)
        d = (r - np.interp(l[:, 1], [0.15, 0.20, 0.235, 0.262], [1.0, 1.02, 0.99, 0.90]).astype(np.float32)) * 0.092
        d = np.maximum(d, l[:, 1] - 0.252 + 0.010 * r**2 - 0.0020 * noise3(l, 28, 2))
        return np.maximum(np.maximum(d, low(l) - l[:, 1]), -np.maximum((r - 0.930) * 0.092, l[:, 1] - 0.230))

    def cap_look(p, n, l):
        c, r = cloth(p, n, l)
        c = c * (1 - 0.40 * (line(l[:, 1] - low(l) - 0.030, 0.0012) + line(l[:, 1] - 0.240, 0.0012)))[:, None]
        tag = (np.abs(l[:, 0]) < 0.020) & (np.abs(l[:, 1] - 0.205) < 0.0085) & (l[:, 2] > 0)
        return np.where(tag[:, None], np.where((np.abs(l[:, 1] - 0.205) < 0.003)[:, None], MARK, DEEP), c), r

    add(mesh(cap, (-0.12, 0.13, -0.15), (0.12, 0.28, 0.14), 0.0040, 1100), cap_look, "head", m=H, shape=placed(H, cap), relief=lambda p, l: weave(p) + ((l[:, 1] - low(l)) < 0.030) * 0.0010)
    bm, rows = bmesh.new(), []
    for i in range(13):
        a = math.radians(-58 + 116 * i / 12)
        k = max(math.cos(a * 90 / 58 * 0.98), 0.0) ** 0.7
        rows.append([(math.sin(a) * (0.0905 + 0.030 * k * t), 0.1685 - 0.020 * k * t - 0.010 * math.sin(a) ** 2 * (0.3 + t), math.cos(a) * 0.1130 - 0.006 + 0.062 * k * t) for t in (0, 0.33, 0.66, 1.0)])
    top_v, low_v = ([[bm.verts.new((x, y + s * 0.0018, z)) for x, y, z in r] for r in rows] for s in (1, -1))
    for i in range(12):
        for j in range(3):
            bm.faces.new((top_v[i][j], top_v[i + 1][j], top_v[i + 1][j + 1], top_v[i][j + 1]))
            bm.faces.new((low_v[i][j], low_v[i][j + 1], low_v[i + 1][j + 1], low_v[i + 1][j]))
        bm.faces.new((top_v[i][3], top_v[i + 1][3], low_v[i + 1][3], low_v[i][3]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, cloth, "head", m=H, smooth=70)
else:
    add(mesh(helmet, (-0.15, 0.06, -0.19), (0.15, 0.33, 0.17), 0.0046, 1600), helmet_look, "head", m=H, shape=placed(H, helmet), relief=lambda p, l: weave(p) * (not HEAVY) - line(l[:, 1] - rim_at(l[:, 2]) - 0.012, 0.0013) * 0.0010)
    gun_metal = plain(c3(0x26292B), 0.45, 0.5)
    add(join(box((0.034, 0.050, 0.012), (0, 0.222, 0.1235 + swell), 0.003, 1), box((0.046, 0.016, 0.014), (0, 0.196, 0.1310 + swell), 0.003, 1)), gun_metal, "head", m=H)
    # Straps: from the ears to the chin and around the nape
    # Laid on the face at every step: each chin is another one
    marks = A((0.083, 0.115, 0.038), (0.076, 0.092, 0.036), (0.066, 0.066, 0.042), (0.046, 0.046, 0.066), (0.022, 0.0415, 0.092), (0, 0.0405, 0.099))
    front = [on_face([np.interp(t, range(6), marks[:, i]) for i in range(3)], 0.0032) for t in np.linspace(0, 5, 16)]
    if not MAN:
        # Her chin is longer: from the front, not to the closest skin, which is the one below
        for i, t in enumerate(np.linspace(0, 5, 16)):
            p = V([float(np.interp(t, range(6), marks[:, k])) for k in range(3)])
            away = V((p.x, 0, p.z)).normalized()
            hit = tree.ray_cast(p + away * 0.05, -away)[0]
            if t > 2 and hit:
                front[i] = hit + away * 0.0036
    strap_look = lambda p, n, l: (BLACK * 1.15 * grain(p) * (1 + 0.5 * (every(p[:, 1] + p[:, 0] * 0.6, 0.004) < 0.0007))[:, None], np.full(len(p), 0.7, np.float32))
    from_ = from_head((0, 0.10, 0.0))
    add(ribbon(front + [V((-p.x, p.y, p.z)) for p in front[-2::-1]], 0.016, 0.0025, from_), strap_look, "head", m=H)
    add(ribbon([on_face(p) for p in ((0.070, 0.074, 0.038), (0.074, 0.086, 0.004), (0.070, 0.100, -0.040), (0.058, 0.108, -0.070))], 0.012, 0.0025, from_), strap_look, "head", True, m=H)

if HEAVY:
    # Plates over the ears, joined to the shell, and a visor pushed up
    cheek = lambda p: np.maximum.reduce([np.abs(ball((0, 0.150, -0.010), (0.108, 0.150, 0.124))(p)) - 0.0055, np.hypot((p[:, 1] - 0.108) * 0.86, p[:, 2] + 0.006) - 0.050, 0.05 - p[:, 0]])
    cheek_edge = lambda l: 0.050 - np.hypot((l[:, 1] - 0.108) * 0.86, l[:, 2] + 0.006)
    add(mesh(cheek, (0.05, 0.04, -0.07), (0.13, 0.17, 0.06), 0.0042, 330), painted(cheek_edge), "head", True, m=H, shape=placed(H, cheek), relief=lambda p, l: -line(cheek_edge(l) - 0.010, 0.0012) * 0.0012)
    tilt = Matrix.Translation(V((0, 0.170, -0.010))) @ rot("x", -30)
    visor = lambda p: np.maximum.reduce([np.abs(ball((0, 0, 0), (0.1335, 0.146, 0.158))(p)) - 0.0035, np.abs(p[:, 1] - 0.018) - 0.031 + np.abs(p[:, 0]) * 0.05, -0.012 - p[:, 2]])
    visor_m = H @ tilt
    glass = lambda p, n, l: (np.where((np.abs(l[:, 1] - 0.018) > 0.023)[:, None], BLACK * 1.2, c3(0x1E2A2C) * (1 + 0.7 * step(l[:, 1], 0.0, 0.04))[:, None]), np.where(np.abs(l[:, 1] - 0.018) > 0.023, 0.5, 0.12).astype(np.float32))
    add(mesh(visor, (-0.16, -0.03, -0.03), (0.16, 0.06, 0.18), 0.0046, 460), glass, "head", m=visor_m, shape=placed(visor_m, visor))
else:
    # Headset with its microphone
    cup = lambda p: np.minimum(brick((0.092, 0.116, -0.014), (0.017, 0.034, 0.026), 0.014)(p), brick((0.107, 0.116, -0.014), (0.006, 0.022, 0.016), 0.005)(p))
    cup_look = lambda p, n, l: (np.where((np.abs(l[:, 0]) < 0.086)[:, None], c3(0x111213), c3(0x3C4440)) * grain(p, 0.6), np.full(len(p), 0.55, np.float32))
    add(mesh(cup, (0.07, 0.07, -0.05), (0.12, 0.16, 0.025), 0.0042, 220), cup_look, "head", True, m=H, shape=placed(H, cup))
    if LIGHT:
        # Close over the cap, whose sides are straight
        arc = [V((math.copysign(abs(math.cos(a)) ** 0.42, math.cos(a)) * (0.107 - 0.011 * math.sin(a) ** 0.42), 0.130 + math.sin(a) ** 0.42 * 0.127, -0.014)) for a in np.linspace(0, math.pi, 17)]
        add(ribbon(arc, 0.016, 0.004, from_head((0, 0.14, -0.014))), plain(BLACK, 0.6), "head", m=H)
    boom = [V((0.098, 0.100, 0.004)), V((0.092, 0.078, 0.040)), V((0.066, 0.062, 0.080)), V((0.036, 0.060, 0.104))]
    add(join(tube(curve_(boom), 0.0026, 6), rod(boom[-1], boom[-1] + V((-0.012, 0.0, 0.004)), 0.0062, 8)), plain(BLACK, 0.6), "head", m=H, smooth=80)
    if not LIGHT:
        # Goggles strapped over the shell
        lift = Matrix.Translation(V((0, 0.170, -0.012))) @ rot("x", -17)
        lens = lambda p: np.maximum.reduce([np.abs(ball((0, 0, 0), (0.127, 0.135, 0.158))(p)) - 0.0100, np.abs(p[:, 1] - 0.034) - 0.027 + 0.010 * np.exp(-((p[:, 0] / 0.018) ** 2)), np.abs(p[:, 0]) - 0.078, 0.05 - p[:, 2]])
        lens_m = H @ lift
        inside = lambda l: (np.abs(l[:, 1] - 0.034) < 0.020 - 0.010 * np.exp(-((l[:, 0] / 0.018) ** 2))) & (np.abs(l[:, 0]) < 0.070) & (ball((0, 0, 0), (0.127, 0.135, 0.158))(l) > 0)
        add(mesh(lens, (-0.10, 0.0, 0.04), (0.10, 0.07, 0.18), 0.0044, 420), lambda p, n, l: (np.where(inside(l)[:, None], c3(0x202B2C) * (1 + 0.8 * step(l[:, 1], 0.02, 0.05))[:, None], BLACK * 1.2 * grain(p)), np.where(inside(l), 0.10, 0.7).astype(np.float32)),
            "head", m=lens_m, shape=placed(lens_m, lens), relief=lambda p, l: inside(l) * -0.0022)

me = Body()
write_character(out, f"squad_{WHO}_{BUILD}", skins, SHOULDER, NECK, SIZE, fit=me, joints=(me.shoulder, me.neck))
