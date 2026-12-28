"""City police officer, a woman, in a navy uniform after photographs of American officers. The badge, the
patch and the name are inventions. It writes a `.chr` and a `.tex` for the skeleton of the game.

    blender -b --factory-startup -P tools/blender-lab/policewoman.py -- FOLDER [texture size]"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from wear import *

out = start()
SIZE = int(sys.argv[-1]) if sys.argv[-1].isdigit() else 2048
SHOULDER, NECK = (0.17213, 0.45676, -0.06052), (0.0, 0.56481, -0.06393)  # those of scientist_f.chr
ELBOW, WRIST = SHOULDER[0] + UPPER_ARM, SHOULDER[0] + UPPER_ARM + FOREARM
Y, Z = HIP + SHOULDER[1], SHOULDER[2]
F = frames(SHOULDER, NECK)
NAVY, NIGHT, BLACK = c3(0x212838), c3(0x1E222B), c3(0x17181A)
GOLD, SILVER, WHITE = c3(0xB8923F), c3(0xA9ADB2), c3(0xC9C7BF)
TONE = c3(0xA9775C)

GLYPHS = dict(P="11110100011000111110100001000010000", O="01110100011000110001100011000101110", L="10000100001000010000100001000011111", I="01110001000010000100001000010001110",
    C="01110100011000010000100001000101110", E="11111100001000011110100001000011111", R="11110100011000111110101001001010001", A="01110100011000111111100011000110001", M="10001110111010110101100011000110001", S="01111100001000001110000010000111110")


def text(u, v, word, tall):
    """1 inside the letters of `word`, centered at the origin and `tall` meters high."""
    dot = tall / 7
    x, y = np.floor(u / dot + len(word) * 3 - 0.5).astype(int), np.floor(3.5 - v / dot).astype(int)
    out_ = np.zeros(len(u), bool)
    for k, ch in enumerate(word):
        i = x - k * 6
        ok = (i >= 0) & (i < 5) & (y >= 0) & (y < 7)
        bits = np.array([c == "1" for c in GLYPHS[ch]])
        out_[ok] |= bits[y[ok] * 5 + i[ok]]
    return out_


def twill(color, rough=0.86):
    """Dark cloth: lint, and the points of the folds a little worn."""
    return lambda p, n, l: (color * grain(p, 1.2) * (1 + np.clip(noise3(p, 300, 1) - 0.55, 0, 1) * 1.2)[:, None], np.full(len(p), rough, np.float32))


# --- Shirt, tucked in the belt
def torso(k):
    return blend(0.05, ball((0, 1.262, -0.040), (0.137 + k, 0.172, 0.088 + k)), both(ball((0.062, 1.240, 0.012), (0.064 + k, 0.066 + k, 0.058 + k))), ball((0, 1.080, -0.018), (0.119 + k, 0.16, 0.088 + k)),
        both(limb((0.03, 1.418, -0.058), (SHOULDER[0] - 0.008, Y - 0.008, Z), 0.040 + k * 0.6, 0.050 + k)))


def arms(k):
    return both(blend(0.03, limb((0.14, Y - 0.006, Z), (ELBOW, Y - 0.002, Z), 0.046 + k, 0.038 + k), limb((ELBOW, Y - 0.002, Z), (WRIST, Y, Z), 0.038 + k, 0.025 + k)))


shirt = lambda p: np.maximum(np.maximum(blend(0.045, torso(0.013), arms(0.013))(p), 0.955 - p[:, 1]), arm_x(p) - 0.700)
jacket_bm, jacket_fine = drape(shirt, blend(0.04, torso(0.0), arms(0.0)), (-0.72, 0.94, -0.19), (0.72, 1.50, 0.15), 4700,
    slack=lambda p: np.where((arm_x(p) > 0.18)[:, None], A(0.13, 0.03, 0.03), A(0.03, 0.08, 0.03)), out=0.009,
    pin=lambda p: np.maximum.reduce([step(arm_x(p), 0.660, 0.680), step(p[:, 1], 1.405, 1.425), step(-p[:, 1], -1.005, -0.985)]),
    open_=lambda p: (arm_x(p) > 0.6975) | (p[:, 1] < 0.9575) | ((p[:, 1] > 1.418) & (arm_x(p) < 0.052)))

yoke = lambda p: line(p[:, 1] - 1.352 - arm_x(p) * 0.10, 0.0012) * (p[:, 2] > -0.03) * (arm_x(p) < 0.15)
chest = lambda p: (arm_x(p) - 0.070, p[:, 1] - 1.262)  # the middle of each pocket


def jacket_look(p, n, l):
    c, r = twill(NAVY)(p, n, l)
    x, y, front = arm_x(p), p[:, 1], p[:, 2] > -0.02
    c = c * (1 - 0.45 * line(p[:, 0] - 0.016, 0.0012) * front * (y < 1.40))[:, None]
    button = front & (np.hypot(p[:, 0], every(y, 0.078)) < 0.0052) & (y < 1.385) & (x < 0.05)
    c = np.where(button[:, None], GOLD * 0.9, c)
    u, v = chest(p)
    edge = np.maximum(np.abs(u) - 0.043, np.abs(v) - 0.050)
    flap = np.abs(v - 0.030 + np.abs(u) * 0.12)
    c = c * (1 - 0.5 * front * (line(edge, 0.0013) + line(flap, 0.0013) * (edge < 0)))[:, None]
    c = np.where((front & (np.hypot(u, v - 0.026) < 0.0052))[:, None], GOLD * 0.9, c)
    c = c * (1 - 0.35 * line(x - 0.632, 0.0013) * (y > 1.25))[:, None]
    # A shield on both shoulders
    s, a = x - 0.262, np.arctan2(p[:, 2] - Z, y - Y) * 0.052 - 0.012
    up = -s / 0.040
    wide = np.where(up > -0.2, 0.031, 0.031 * np.sqrt(np.clip(1 - ((up + 0.2) / 0.85) ** 2, 0, 1)))
    inside = (np.abs(a) < wide) & (up < 1) & (up > -1.05) & (y > 1.25)
    rim = inside & ((np.abs(a) > wide - 0.0032) | (up > 0.90))
    c = np.where(inside[:, None], c3(0x16203A) * grain(p), c)
    r5 = np.hypot(a, s - 0.008)
    t5 = np.arctan2(a, -(s - 0.008))
    c = np.where((inside & (star(r5, t5, 0.0140)))[:, None], SILVER, c)
    c = np.where((inside & text(a * np.sign(p[:, 0]), -s - 0.024, "POLICE", 0.0085))[:, None], GOLD * 1.15, c)
    c = np.where(rim[:, None], GOLD, c)
    return c, np.where(button | inside, 0.7, r).astype(np.float32)


def jacket_relief(p, l):
    front = p[:, 2] > -0.02
    u, v = chest(p)
    edge = np.maximum(np.abs(u) - 0.043, np.abs(v) - 0.050)
    s, a = arm_x(p) - 0.262, np.arctan2(p[:, 2] - Z, p[:, 1] - Y) * 0.052 - 0.012
    patch = (np.abs(a) < 0.031) & (np.abs(s) < 0.040) & (p[:, 1] > 1.25)
    return weave(p) * 0.6 + front * (edge < 0) * 0.0011 + front * (edge < 0) * (v > 0.030 - np.abs(u) * 0.12) * 0.0009 + patch * 0.0009 - line(p[:, 0] - 0.016, 0.0012) * front * (p[:, 1] < 1.40) * 0.0009 - line(arm_x(p) - 0.632, 0.0013) * 0.0008


add(jacket_bm, jacket_look, "jacket", layer=0, fine=jacket_fine, relief=jacket_relief)

# Collar with its two points, over a white shirt
throat = blend(0.02, limb((0, 1.405, -0.060), (0, 1.480, -0.064), 0.066, 0.055))


def collar(p):
    x, y, z = arm_x(p), p[:, 1], p[:, 2]
    stand = np.maximum(np.maximum(throat(p) - 0.002, -(throat(p) + 0.003)), np.maximum(y - 1.474 + (z + 0.06) * 0.40, 1.405 - y))
    wing = brick((0.036, 1.398, 0.012), (0.024, 0.026, 0.0028), 0.0024, rot("z", 24).to_3x3() @ rot("x", -28).to_3x3())(np.stack([x, y, z], 1))
    slit = 0.010 + np.clip(1.46 - y, 0, 0.1) * 0.1 - x
    return np.minimum(np.where(z > -0.02, np.maximum(stand, slit), stand), wing)


add(mesh(collar, (-0.10, 1.35, -0.15), (0.10, 1.50, 0.06), 0.0032, 620), twill(NAVY), "body", layer=0, shape=collar, relief=lambda p, l: weave(p))
tee = lambda p: np.maximum(np.maximum(throat(p) + 0.006, p[:, 1] - 1.444 + (p[:, 2] + 0.06) * 0.35), 1.36 - p[:, 1])
add(mesh(tee, (-0.09, 1.34, -0.15), (0.09, 1.50, 0.04), 0.006, 160), lambda p, n, l: (BLACK * grain(p), np.full(len(p), 0.9, np.float32)), "body", layer=0, shape=tee)

# --- Trousers
# (the axes of each leg are those of the bones)
T, S = F[LT], F[LS]
Ti = np.array(T.inverted(), np.float32)
in_leg = lambda p: p @ Ti[:3, :3].T + Ti[:3, 3]


def leg(k):
    def f(p):
        q = in_leg(p)
        d = blend(0.05, limb((0.0, -0.02, -0.004), (0, -0.42, 0.004), 0.078 + k, 0.056 + k), limb((0, -0.42, 0.002), (0, -0.80, -0.018), 0.056 + k, 0.058 + k), ball((0.0, -0.06, -0.034), (0.074 + k, 0.11, 0.066 + k)))(q)
        return np.maximum(d, -0.812 - q[:, 1])

    return f


pelvis = lambda k: blend(0.06, ball((0, 0.930, -0.004), (0.150 + k, 0.105, 0.094 + k)), both(ball((0.066, 0.885, -0.040), (0.076 + k, 0.085, 0.064 + k))), ball((0, 1.02, -0.014), (0.122 + k, 0.08, 0.088 + k)))
trousers = blend(0.045, pelvis(0.006), both(leg(0.010)))
trousers_bm, trousers_fine = drape(trousers, blend(0.03, pelvis(-0.006), both(leg(-0.010))), (-0.27, 0.09, -0.19), (0.27, 1.06, 0.18), 3700,
    slack=lambda p: A(0.02, 0.0, 0.02) + A(0, 1, 0) * (0.05 + 0.07 * step(-p[:, 1], -0.55, -0.25))[:, None], out=0.010,
    pin=lambda p: np.maximum(step(p[:, 1], 0.955, 0.975), step(-p[:, 1], -0.130, -0.118)),
    open_=lambda p: (p[:, 1] > 1.035) | (np.where(p[:, 0] > 0, in_leg(p)[:, 1], in_leg(p * A(-1, 1, 1))[:, 1]) < -0.808))


def trousers_look(p, n, l):
    c, r = twill(NIGHT)(p, n, l)
    q = in_leg(np.abs(p) * A(1, 0, 0) + p * A(0, 1, 1))
    c = c * (1 - 0.5 * line(q[:, 2] + 0.004, 0.0013) * (q[:, 0] > 0) * (q[:, 1] < 0.02))[:, None]
    c = c * (1 - 0.5 * line(p[:, 0], 0.0013) * (p[:, 1] > 0.86) * (p[:, 2] > 0))[:, None]
    c = c * (1 - 0.5 * line(np.abs(p[:, 0]) * 0.6 + p[:, 1] - 1.035, 0.0014) * (p[:, 2] > 0.0) * (p[:, 1] > 0.90))[:, None]
    return dust(c, p, 0.10), r


add(trousers_bm, trousers_look, "legs", layer=0, fine=trousers_fine, relief=lambda p, l: weave(p) * 0.6)
boots(S, c3(0x1E1E20), c3(0x161617), c3(0x101011), c3(0x0B0B0C), dirty=0.10, rough=0.42)

# --- Duty belt, and what hangs from it
waist = lambda p: np.minimum(pelvis(0.010)(p), torso(0.016)(p))
belt = band(waist, Matrix.Identity(4), 0.972, 1.026, 0.007)


def belt_look(p, n, l):
    y = p[:, 1] - 0.999
    c = BLACK * grain(p) * (1 - 0.5 * stitch(p[:, 0] + p[:, 2], np.abs(y) - 0.022))[:, None]
    buckle = (np.abs(p[:, 0]) < 0.030) & (np.abs(y) < 0.024) & (p[:, 2] > 0)
    hole = (np.abs(p[:, 0]) < 0.020) & (np.abs(y) < 0.014)
    c = np.where((buckle & ~hole)[:, None], SILVER * 0.8, c)
    keeper = np.isin(np.round(np.degrees(np.arctan2(p[:, 0], p[:, 2])) / 12), (-3, 3, 12, -12))
    c = np.where((keeper & ~buckle)[:, None], c * 1.35, c)
    return c, np.where(buckle & ~hole, 0.30, 0.42).astype(np.float32)


add(mesh(belt, (-0.22, 0.95, -0.18), (0.22, 1.05, 0.16), 0.0042, 620), belt_look, "hips", shape=belt, relief=lambda p, l: ((np.abs(p[:, 0]) < 0.030) & (np.abs(p[:, 1] - 0.999) < 0.024) & (p[:, 2] > 0)) * 0.002)
at_belt = Stick(mesh(waist, (-0.22, 0.90, -0.18), (0.22, 1.08, 0.16), 0.008), 0.0)
hide = lambda p, n: BLACK * 1.15
for a in (38, 24):
    pouch((0.036, 0.098, 0.028), at_belt(0, 0.992, toward=a, out_=0.008), hide, rig="hips", flap=0.34, rough=0.45)  # magazines
pouch((0.080, 0.076, 0.026), at_belt(0, 0.995, toward=150, out_=0.008), hide, rig="hips", flap=0.55, rough=0.45)  # handcuffs
pouch((0.046, 0.080, 0.032), at_belt(0, 0.995, toward=-150, out_=0.008), hide, rig="hips", flap=0.4, rough=0.45)  # gloves
pouch((0.038, 0.105, 0.034), at_belt(0, 0.985, toward=-40, out_=0.008), hide, rig="hips", flap=0.3, rough=0.45)  # spray
smooth_black = lambda rough: (lambda p, n, l: (BLACK * 1.1 * grain(p, 0.6), np.full(len(p), rough, np.float32)))
# Radio, with its cable to the shoulder
radio_m = at_belt(0, 0.985, toward=88, out_=0.012)
add(join(box((0.056, 0.120, 0.034), (0, 0.010, 0.016), 0.006, 1), box((0.060, 0.070, 0.038), (0, -0.030, 0.016), 0.005, 1)), smooth_black(0.5), "hips", m=radio_m)
add(join(rod((0.014, 0.07, 0.012), (0.014, 0.185, 0.012), 0.0050, 8, 0.0035), rod((-0.012, 0.068, 0.016), (-0.012, 0.086, 0.016), 0.0075, 10)), smooth_black(0.5), "hips", m=radio_m)
# Holster with its pistol
hold = at_belt(0, 0.915, toward=-88, out_=0.020)
holster = lambda p: np.minimum(blend(0.01, brick((0.004, -0.020, 0.014), (0.031, 0.070, 0.019), 0.012), brick((0.006, 0.045, 0.012), (0.036, 0.032, 0.022), 0.012))(p), brick((0, 0.080, -0.002), (0.024, 0.045, 0.004), 0.003)(p))
add(mesh(holster, (-0.06, -0.11, -0.02), (0.06, 0.14, 0.05), 0.0045, 420), lambda p, n, l: (BLACK * grain(p) * (1 - 0.4 * stitch(l[:, 1], np.abs(l[:, 0] - 0.004) - 0.026))[:, None], np.full(len(p), 0.42, np.float32)), "hips", m=hold, shape=placed(hold, holster))
gun = join(slab([(-0.034, 0.052), (0.028, 0.052), (0.028, 0.088), (-0.040, 0.088)], 0.013, 0.003, 1), slab([(0.004, 0.082), (0.034, 0.078), (0.056, 0.160), (0.026, 0.168)], 0.014, 0.004, 1))
add(gun, lambda p, n, l: (BLACK * grain(p) * (1 - 0.4 * ((every(l[:, 1], 0.005) < 0.001) & (l[:, 1] > 0.095)))[:, None], np.full(len(p), 0.45, np.float32)), "hips", m=hold @ Matrix.Translation(V((0, -0.012, 0.014))) @ rot("y", 0))

# --- Badge, name, microphone
at_chest = Stick(mesh(torso(0.013), (-0.2, 1.0, -0.18), (0.2, 1.5, 0.12), 0.008), 0.6)


def shield(p, n, l):
    x, y = l[:, 0], l[:, 1]
    r, a = np.hypot(x, y - 0.002), np.arctan2(x, y - 0.002)
    c = GOLD * (0.92 + 0.22 * np.cos(a * 24))[:, None]
    c = np.where((r < 0.0160)[:, None], SILVER * 1.05, c)
    c = np.where((r < 0.0118)[:, None], c3(0x1C2C55), c)
    c = np.where((star(r, a, 0.0106))[:, None], GOLD * 1.2, c)
    c = np.where((np.abs(y - 0.0245) < 0.0050)[:, None] & (np.abs(x) < 0.020)[:, None], c3(0x1C2C55), c)
    c = np.where(text(x, y - 0.0245, "POLICE", 0.0062)[:, None], GOLD * 1.3, c)
    return c, np.full(len(p), 0.26, np.float32)


rim = [(0.000, -0.038), (0.014, -0.030), (0.023, -0.014), (0.024, 0.006), (0.021, 0.020), (0.024, 0.031), (0.012, 0.030), (0.0, 0.036)]
bm = bmesh.new()
face_ = bm.faces.new([bm.verts.new((x, y, 0)) for x, y in rim + [(-x, y) for x, y in rim[-2:0:-1]]])
up = bmesh.ops.extrude_face_region(bm, geom=[face_])["geom"]
bmesh.ops.translate(bm, verts=[g for g in up if isinstance(g, bmesh.types.BMVert)], vec=(0, 0, 0.0035))
outward(bm)
add(bm, shield, "body", m=at_chest(0.072, 1.322, out_=0.010), dense=2.6, relief=lambda p, l: 0.0012 * np.cos(np.arctan2(l[:, 0], l[:, 1]) * 24) * (np.hypot(l[:, 0], l[:, 1]) > 0.016) + 0.0012 * (np.hypot(l[:, 0], l[:, 1] - 0.002) < 0.016))
add(box((0.060, 0.014, 0.003), round_=0.001), lambda p, n, l: (np.where(text(l[:, 0], l[:, 1], "PALMER", 0.0080)[:, None], c3(0x0A0A0A), GOLD), np.full(len(p), 0.30, np.float32)), "body", m=at_chest(-0.070, 1.322, out_=0.010), dense=2.2)
mic = at_chest(0.112, 1.372, out_=0.022, turn=8)
add(join(box((0.044, 0.062, 0.026), (0, 0, 0.008), 0.007, 1), box((0.014, 0.030, 0.010), (0, 0.0, -0.008), 0.002, 1)), lambda p, n, l: (np.where(((np.abs(l[:, 1] + 0.004) < 0.016) & (np.abs(l[:, 0]) < 0.014) & (every(l[:, 1], 0.005) < 0.0012) & (l[:, 2] > 0.012))[:, None], c3(0x040404), BLACK * 1.2 * grain(p)), np.full(len(p), 0.5, np.float32)), "body", m=mic)
cable = [mic @ V((0, -0.030, 0.006)), mic @ V((0.004, -0.060, 0.002)), at_chest(0.125, 1.24, out_=0.016).translation, at_chest(0.122, 1.12, out_=0.014).translation, at_belt(0, 1.045, toward=80, out_=0.020).translation]
add(tube(curve_(cable), 0.0032, 6), smooth_black(0.55), "body", smooth=80)

# --- Head
EYES = V((0, HIP + NECK[1] + 0.1230, NECK[2] + 0.0760))
her = Head("female", EYES, 0.97)
HAIR = c3(0x21160F)
region = lambda q: np.minimum(np.maximum(q[:, 1] - 0.056 + np.abs(q[:, 0]) * 0.10, np.minimum(-0.052 - q[:, 2] - np.clip(0.01 - q[:, 1], 0, 0.1) * 0.75, 9)), q[:, 1] + 0.062 + np.clip(-0.10 - q[:, 2], -0.05, 0.05) * 0.2)
ear = lambda q: np.hypot(q[:, 1] + 0.022, q[:, 2] + 0.082) - 0.037


def strands(q):
    """Hair combed back to the bun: noise that is long along it."""
    d = q - A(0, 0.004, -0.178)
    turn = np.arctan2(d[:, 0], d[:, 1])
    far = np.linalg.norm(d, axis=1)
    ring = np.stack([np.cos(turn) * 2.2, np.sin(turn) * 2.2, far * 1.6], 1)
    return noise3(ring, 26, 2) * 0.6 + noise3(ring, 90, 1) * 0.5


her_look = her.look(TONE, c3(0x9C5148), c3(0x24180F), thick=0.0031, lash=0.75)


def with_hair(p, n, l):
    c, r = her_look(p, n, l)
    q = (p - her.at) / her.size
    k = np.clip((region(q) + 0.004 + strands(q) * 0.004) / 0.007, 0, 1) * np.clip(ear(q) / 0.006, 0, 1)
    return c + (HAIR * (1 + 0.4 * strands(q))[:, None] - c) * k[:, None], r


her.dress(4300, with_hair, c3(0x4A2F1C))


def hair(p):
    q = (p - her.at) / her.size
    k = np.minimum(step(region(q), 0.0, 0.020), step(ear(q), -0.002, 0.014))
    cap_ = her.near(p) + 0.0035 - 0.0105 * k - 0.0010 * strands(q) * k
    bun = ball((0, 0.004, -0.186), (0.036, 0.033, 0.026))(q) - 0.0020 * noise3(np.stack([np.hypot(q[:, 0], q[:, 1] - 0.004) * 9, np.arctan2(q[:, 0], q[:, 1] - 0.004) * 0.35, q[:, 2] * 0], 1), 26, 2)
    return np.minimum(cap_, bun)


def hair_look(p, n, l):
    q = (p - her.at) / her.size
    s = strands(q)
    tie = np.abs(np.linalg.norm(q - A(0, 0.004, -0.170), axis=1) - 0.030) < 0.002
    return np.where(tie[:, None], BLACK, HAIR * (1.0 + 0.75 * s)[:, None]), np.clip(0.46 - s * 0.10, 0.3, 0.6).astype(np.float32)


box_ = lambda a, b: (tuple(V(a) * her.size + EYES), tuple(V(b) * her.size + EYES))
hair_bm = mesh(hair, *box_((-0.10, -0.08, -0.225), (0.10, 0.125, 0.02)), 0.0036)
hv, ht = arrays(hair_bm)
hq = (hv - her.at) / her.size
buried = her.near(hv) < -0.0015
bmesh.ops.delete(hair_bm, geom=[f for f in hair_bm.faces if all(buried[x.index] for x in f.verts)], context="FACES")
add(reduce(hair_bm, 1500), hair_look, "head", fine=Fine(hv, ht, fold=0.002, strength=0.3, soft=10), relief=lambda p, l: strands((p - her.at) / her.size) * 0.0007, dense=1.2)

# --- Cap with eight points
H = Matrix.Translation(EYES) @ Matrix.Scale(her.size, 4) @ Matrix.Translation(V((0, 0.056, -0.071))) @ rot("x", -5)


def cap(l):
    x, y, z = l[:, 0] / 0.0870, l[:, 1], l[:, 2] / 0.1090
    a = np.arctan2(x, z)
    r = np.hypot(x, z)
    flare = np.interp(y, [-0.02, 0.026, 0.030, 0.058, 0.066], [1.0, 1.0, 1.03, 1.27, 1.25]).astype(np.float32)
    corner = 1 + 0.045 * step(y, 0.026, 0.056) * (np.abs(np.cos(a * 4)) - 0.55)
    d = (r - flare * corner) * 0.088
    top_ = y - 0.066 - 0.006 * np.clip(1 - r, 0, 1) - z * 0.006 + 0.0015 * noise3(l, 30, 2)
    d = np.maximum(d, top_)
    d = np.maximum(d, -0.010 - y)
    return np.maximum(d, -np.maximum((r - 0.965) * 0.09, y - 0.050))


def cap_look(p, n, l):
    x, y, z = l.T
    c, r = twill(NAVY)(p, n, l)
    ring = (y < 0.024) & (y > -0.009)
    c = np.where(ring[:, None], c3(0x15171C) * grain(p), c)
    a = np.arctan2(x / 0.087, z / 0.109)
    c = c * (1 - 0.45 * line((every(a + math.pi / 8, math.pi / 4)) * 0.1, 0.0011) * (y > 0.03) * (np.hypot(x, z) > 0.05))[:, None]
    c = c * (1 - 0.45 * line(y - 0.0245, 0.0012))[:, None]
    return c, r


add(mesh(cap, (-0.13, -0.03, -0.16), (0.13, 0.09, 0.16), 0.0040, 1300), cap_look, "head", m=H, shape=placed(H, cap), relief=lambda p, l: weave(p) - line(l[:, 1] - 0.0245, 0.0012) * 0.001)
bm, rows = bmesh.new(), []
for i in range(13):
    a = math.radians(-62 + 124 * i / 12)
    k = math.cos(a * 90 / 62 * 0.98) ** 0.75
    row = []
    for t in (0, 0.33, 0.66, 1.0):
        reach = 0.048 * k * t
        row.append((math.sin(a) * (0.0885 + reach * 0.55), -0.004 - reach * 0.52 - 0.010 * (math.sin(a) ** 2) * (0.4 + t), math.cos(a) * 0.1110 + reach))
    rows.append(row)
top_v = [[bm.verts.new((x, y + 0.0016, z)) for x, y, z in r] for r in rows]
low_v = [[bm.verts.new((x, y - 0.0016, z)) for x, y, z in r] for r in rows]
for i in range(12):
    for j in range(3):
        bm.faces.new((top_v[i][j], top_v[i + 1][j], top_v[i + 1][j + 1], top_v[i][j + 1]))
        bm.faces.new((low_v[i][j], low_v[i][j + 1], low_v[i + 1][j + 1], low_v[i + 1][j]))
    bm.faces.new((top_v[i][3], top_v[i + 1][3], low_v[i + 1][3], low_v[i][3]))
    bm.faces.new((top_v[i][0], low_v[i][0], low_v[i + 1][0], top_v[i + 1][0]))
bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
add(bm, lambda p, n, l: (c3(0x0D0D0F) * grain(p, 0.5), np.full(len(p), 0.16, np.float32)), "head", m=H, smooth=70)
strap = [V((math.sin(a) * 0.0905, 0.0045, math.cos(a) * 0.1125)) for a in np.linspace(math.radians(-88), math.radians(88), 13)]
add(ribbon(strap, 0.011, 0.0028, lambda p: V((p.x, 0, p.z))), lambda p, n, l: (GOLD * grain(p, 0.6), np.full(len(p), 0.34, np.float32)), "head", m=H)
badge = bmesh.new()
face_ = badge.faces.new([badge.verts.new((x * 0.86, y * 0.86, 0)) for x, y in rim + [(-x, y) for x, y in rim[-2:0:-1]]])
up = bmesh.ops.extrude_face_region(badge, geom=[face_])["geom"]
bmesh.ops.translate(badge, verts=[g for g in up if isinstance(g, bmesh.types.BMVert)], vec=(0, 0, 0.003))
outward(badge)
add(badge, shield, "head", m=H @ Matrix.Translation(V((0, 0.040, 0.1235))) @ rot("x", 22), dense=2.4)

# --- Hands, with a watch
fore_m = bone((ELBOW, Y, Z), (WRIST, Y, Z), (0, -1, 0))
wrist_m = Matrix.Translation(V((WRIST, Y, Z))) @ fore_m.to_3x3().to_4x4() @ Matrix.Scale(0.90, 4)
grip = mirrored(hand((24, 46, 34), 3, (30, 38, 20), 3))
fist = lambda p: blend(0.012, grip, limb((0, 0.110, 0), (0, 0.0, 0), 0.0300, 0.0262, (1.10, 1, 0.80)))(p)


def hand_look(p, n, l):
    x, y, z = l.T
    c = TONE * (1 + noise3(l, 50, 3)[:, None] * 0.08)
    palm = np.clip((n @ np.array(wrist_m.to_3x3().normalized(), np.float32))[:, 2], 0, 1) * (y < 0.01)
    c = c * (1 + palm[:, None] * A(0.18, 0.10, 0.08))
    joint = np.exp(-(((y + 0.092) / 0.010) ** 2)) * (z < 0) * 0.35
    crease = np.clip(1 - np.abs(noise3(l * A(1, 3, 1), 60, 2)) * 9, 0, 1) * 0.10
    return c * (1 - joint[:, None] * A(0.05, 0.25, 0.25)) * (1 - crease)[:, None], np.full(len(p), 0.55, np.float32)


add(mesh(lambda p: np.maximum(fist(p), p[:, 1] - 0.100), (-0.09, -0.21, -0.06), (0.09, 0.115, 0.10), 0.0030, 1700), hand_look, "hand", True, m=wrist_m, shape=placed(wrist_m, fist), dense=1.2,
    relief=lambda p, l: noise3(l * A(1, 2.5, 1), 220, 2) * 0.00016)

write_character(out, "policewoman", skins, SHOULDER, NECK, SIZE)
