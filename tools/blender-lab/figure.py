"""A man in clay: head, hands, feet and muscles. The statue and the marine are made of them.

Every part has its own axes: Y up along the bone, Z ahead, the origin in the joint."""

import math

import numpy as np
from mathutils import Matrix, Vector

from clay import A, ball, blend, both, brick, carve, limb, noise3


def placed(m, shape, scale=1.0):
    """`shape` moved by the matrix `m`."""
    inv = np.array(m.inverted(), np.float32)

    def f(p):
        return shape((p @ inv[:3, :3].T + inv[:3, 3]) / scale) * scale

    return f


def bone(a, b, face):
    """Axes of a limb from `a` to `b`: -Y runs along it and +Z leans towards `face`."""
    a, b = Vector(a), Vector(b)
    y = (a - b).normalized()
    f = Vector(face)
    z = (f - y * f.dot(y)).normalized()
    x = y.cross(z)
    return Matrix.Translation(a) @ Matrix((x, y, z)).transposed().to_4x4()


def skull(open_=1.0, stern=0.0):
    """Head and neck. The origin is the joint of the neck; the chin is at 0.035 and the crown at 0.262."""
    base = blend(0.030,
        ball((0, 0.176, -0.012), (0.0760, 0.086, 0.099)),
        ball((0, 0.150, 0.030), (0.0640, 0.070, 0.0615)),
        ball((0, 0.098, 0.036), (0.0560, 0.058, 0.0520)),
        both(limb((0.0535, 0.088, 0.004), (0.020, 0.050, 0.074), 0.0155, 0.0150)),
        limb((0, -0.06, -0.022), (0, 0.10, -0.012), 0.061, 0.055))
    base = blend(0.024, base,
        ball((0, 0.0470, 0.0865), (0.0200, 0.0160, 0.0140)),
        both(ball((0.0450, 0.1130, 0.0590), (0.0190, 0.0130, 0.0185))),
        both(ball((0.0330, 0.0860, 0.0640), (0.0200, 0.0240, 0.0190))),
        both(limb((0.012, 0.1545, 0.0865), (0.046, 0.1540, 0.0680), 0.0090, 0.0085)),
        ball((0, 0.0790, 0.0790), (0.0260, 0.0200, 0.0190)))
    base = blend(0.014, base, both(limb((0.030, -0.045, 0.022), (0.056, 0.085, -0.020), 0.011, 0.012)), ball((0, 0.010, 0.036), (0.011, 0.013, 0.010)))
    base = carve(0.013, base, both(ball((0.0325, 0.1385, 0.1010), (0.0185, 0.0120, 0.0185))), both(ball((0.0800, 0.158, 0.045), (0.010, 0.022, 0.028))))
    base = blend(0.010, base,
        limb((0, 0.1530, 0.0880), (0, 0.1100, 0.1110), 0.0070, 0.0085), ball((0, 0.1065, 0.1105), (0.0098, 0.0082, 0.0095)),
        both(ball((0.0112, 0.1035, 0.1000), (0.0062, 0.0062, 0.0095))))
    base = carve(0.003, base, both(ball((0.0056, 0.0975, 0.1060), (0.0034, 0.0032, 0.0055))), limb((0, 0.096, 0.1065), (0, 0.0885, 0.1050), 0.0020, 0.0026))
    # Eyes behind their lids
    eye = both(ball((0.0318, 0.1370, 0.0765), 0.0128))
    slit = both(lambda p: (np.linalg.norm((p - A(0.0318, 0.1366 - 0.0008 * stern, 0.0915)) / A(0.0140, 0.0050 * open_, 0.0150), axis=1) - 1) * 0.0050)
    lids = carve(0.0008, both(ball((0.0318, 0.1370, 0.0765), (0.0162, 0.0152, 0.0152))), slit)
    base = carve(0.0008, blend(0.007, base, lids), slit)
    base = blend(0.0008, base, eye)
    # Mouth
    upper = both(limb((0.0045, 0.0825, 0.1008), (0.0245, 0.0772, 0.0915), 0.0050, 0.0030))
    lower = both(limb((0.0060, 0.0706, 0.0978), (0.0205, 0.0742, 0.0920), 0.0062, 0.0032))
    base = blend(0.005, base, upper, lower)
    base = carve(0.0018, base, both(limb((0, 0.0770, 0.1062), (0.0270, 0.0755, 0.0945), 0.0013, 0.0013)))
    base = carve(0.012, base, limb((-0.010, 0.0615, 0.1040), (0.010, 0.0615, 0.1040), 0.0030, 0.0030))
    ear = carve(0.006, ball((0.079, 0.124, -0.010), (0.0085, 0.0300, 0.0175)), ball((0.0885, 0.127, -0.006), (0.0085, 0.0205, 0.0110)))
    ear = blend(0.004, ear, ball((0.0775, 0.099, -0.003), (0.0065, 0.0085, 0.0085)), ball((0.081, 0.121, 0.004), (0.005, 0.007, 0.005)))
    return blend(0.006, base, both(ear))


def hand(curl=(20, 30, 20), spread=4, thumb=(25, 20, 15), fan=0.0, size=1.0):
    """Left hand from the wrist: fingers to -Y, the palm looks to +Z and the thumb is at -X.

    `curl` are the degrees of each joint of the fingers."""
    parts = [brick((0, -0.052, 0.0), (0.040, 0.044, 0.0135), 0.0125), limb((0, 0.03, 0), (0, -0.02, 0), 0.0255, 0.026, (1.12, 1, 0.8)), ball((-0.022, -0.038, 0.011), (0.017, 0.028, 0.013)), ball((0.024, -0.045, 0.009), (0.013, 0.032, 0.010))]
    lengths = ((0.044, 0.026, 0.021), (0.048, 0.030, 0.022), (0.045, 0.028, 0.022), (0.036, 0.021, 0.019))
    radii = (0.0098, 0.0100, 0.0095, 0.0083)
    fingers = []
    for i, (ls, r) in enumerate(zip(lengths, radii)):
        x = -0.031 + i * 0.0205
        at, turn = Vector((x, -0.092 + 0.004 * abs(i - 1.2), -0.002)), 0.0
        side = math.radians((i - 1.4) * spread)
        joints = [Vector((x * 0.9, -0.055, -0.002)), at]
        for k, l in enumerate(ls):
            turn += math.radians(curl[k] + fan * i)
            at = at + Vector((math.sin(side) * math.cos(turn), -math.cos(side) * math.cos(turn), math.sin(turn))) * l * size
            joints.append(at)
        chain = [limb(joints[k], joints[k + 1], r * s0, r * s1) for k, (s0, s1) in enumerate(((1.0, 1.08), (1.08, 0.98), (0.98, 0.93), (0.93, 0.80)))]
        fingers.append(blend(0.004, *chain))
    a, b, c = (math.radians(t) for t in thumb)
    p0 = Vector((-0.024, -0.020, 0.006))
    p1 = p0 + Vector((-math.sin(a) * 1.1, -math.cos(a), math.sin(b))).normalized() * 0.046
    p2 = p1 + Vector((-math.sin(a) * 0.55, -math.cos(a), math.sin(b + c))).normalized() * 0.034
    p3 = p2 + Vector((-math.sin(a) * 0.15, -math.cos(a), math.sin(b + 1.6 * c))).normalized() * 0.026
    digit = blend(0.006, limb(p0, p1, 0.0155, 0.0125), limb(p1, p2, 0.0120, 0.0110), limb(p2, p3, 0.0112, 0.0088))
    palm = blend(0.02, *parts)
    return blend(0.004, blend(0.010, palm, digit), *[f for f in fingers])


def mirrored(shape):
    return lambda p: shape(p * A(-1, 1, 1))


def upper_arm(length, big=1.0):
    return blend(0.03, limb((0, 0.0, 0), (0, -length, 0), 0.046 * big, 0.037 * big), ball((0.006, -0.035, -0.002), (0.056 * big, 0.075, 0.058 * big)), ball((0, -length * 0.55, 0.018), (0.034 * big, 0.082, 0.032 * big)), ball((0, -length * 0.48, -0.020), (0.036 * big, 0.090, 0.030 * big)))


def forearm(length, big=1.0):
    return blend(0.025, limb((0, 0, 0), (0, -length, 0), 0.037 * big, 0.0255 * big), ball((0.012, -0.065, 0.004), (0.034 * big, 0.080, 0.036 * big)), ball((-0.014, -0.075, 0.002), (0.030 * big, 0.085, 0.034 * big)), limb((0, -length, 0), (0, -length + 0.03, 0), 0.0255 * big, 0.026, (1.12, 1, 0.85)))


def thigh(length):
    return blend(0.05, limb((0, 0.02, 0), (0, -length, 0.004), 0.083, 0.051), ball((0.020, -length * 0.42, 0.030), (0.055, 0.150, 0.052)), ball((-0.026, -length * 0.62, 0.028), (0.036, 0.085, 0.040)), ball((0, -length * 0.45, -0.034), (0.058, 0.150, 0.046)))


def shin(length):
    return blend(0.03, limb((0, 0, 0), (0, -length, -0.004), 0.048, 0.034), ball((0, 0.002, 0.026), (0.034, 0.036, 0.030)), ball((0.016, -length * 0.30, -0.030), (0.036, 0.098, 0.042)), ball((-0.018, -length * 0.33, -0.028), (0.036, 0.105, 0.042)), limb((0, -length * 0.15, 0.024), (0, -length * 0.8, 0.012), 0.024, 0.020), both(ball((0.026, -length, -0.004), (0.014, 0.017, 0.016))))


def foot():
    """Left foot; the origin is the ankle, 0.085 over the sole."""
    toes = [limb((-0.024 + i * 0.0165, -0.066, 0.115 - 0.006 * i), (-0.027 + i * 0.0185, -0.070, 0.163 - 0.0075 * i - 0.0012 * i * i), 0.0135 if i == 0 else 0.0098, 0.0125 if i == 0 else 0.0088) for i in range(5)]
    body = blend(0.03, limb((0, 0.03, -0.006), (0, -0.025, -0.012), 0.036, 0.037), ball((0, -0.050, -0.040), (0.033, 0.036, 0.036)), limb((0, -0.020, 0.010), (0.002, -0.058, 0.105), 0.034, 0.026), limb((0.022, -0.062, 0.0), (0.030, -0.066, 0.095), 0.020, 0.018), ball((-0.016, -0.062, 0.105), (0.026, 0.021, 0.028)))
    return carve(0.006, blend(0.007, body, *toes), lambda p: p[:, 1] + 0.084)
