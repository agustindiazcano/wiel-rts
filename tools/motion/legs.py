"""Legs with the sole on the ground, the same way as src/game/legs.rs.

The boot has no bone: it goes with the shin. But the matrix of the shin may have a front that is not
square to its length, and that works as an ankle: the length follows the leg and the front, the sole.
A sole is given by three numbers: where its heel would be if it were flat, how much its toe points down
(`pitch`) and the height of its lowest end. It stands on the heel with the toe up, and on the toe with
the heel up, so going from one to the other moves nothing.
"""

import numpy as np

import skeleton as sk

SOLE = sk.SHIN + sk.BOOT
LENGTH = sk.TOE - sk.HEEL
REACH = sk.THIGH + SOLE - 0.002


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def sole(heel, face, pitch):
    """Middle of the sole, under the ankle, and the direction of its toe."""
    pitch = np.asarray(pitch)[..., None]
    toe = face * np.cos(pitch) - np.array([0.0, 1, 0]) * np.sin(pitch)
    return np.where(pitch > 0, heel + face * LENGTH - toe * sk.TOE, heel - toe * sk.HEEL), toe


def leg_to(hip, face, middle, toe):
    """Rotations of thigh, shin and foot. `face` is where the knee bends to."""
    to = middle - hip
    far = np.linalg.norm(to, axis=-1, keepdims=True)
    way = to / far
    d = np.clip(far, abs(sk.THIGH - SOLE) + 0.01, REACH)
    along = (sk.THIGH**2 - SOLE**2 + d * d) / (2 * d)
    knee = way * along + unit(face - way * (face * way).sum(-1, keepdims=True)) * np.sqrt(np.maximum(sk.THIGH**2 - along**2, 0))
    down = way * d - knee
    # The foot turns with the toe: its -Y is square to the sole
    side = unit(np.cross(np.broadcast_to([0.0, 1, 0], toe.shape), np.broadcast_to(face, toe.shape)))
    foot = sk.limb(-np.cross(toe, side), toe)
    # The knee is a hinge: the shin has the side of its thigh, even with the heel higher than the knee
    thigh = sk.limb(knee, face)
    return thigh, sk.limb(down, np.cross(sk.qrot(thigh, [1.0, 0, 0]), -unit(down))), foot


# --- The walk of the formulas ---

def hump(x):
    """From 0 up to 1 and back, without a corner at the end."""
    return np.sin(np.pi * x) * np.where(x > 0.5, np.sin(np.pi * x), 1)



def cadence(speed):
    return 2 * np.pi / (0.8 + 0.5 * speed)


def smooth(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


# From a stroll to a sprint (`PACES`, m/s); in between they are mixed. They were fitted to
# the angles of people of docs/ANIMATION_AND_MODELS_RESEARCH.md, inside the limits of check.py.
PACES = (0.8, 1.2, 1.5, 2.9, 3.55, 4.2, 5.45)
P = dict(
    open=(0.455, 0.384, 0.420, 0.340, 0.350, 0.346, 0.340),  # half of the way that the hips go over a planted foot, m
    middle=(-0.153, -0.161, -0.158, -0.185, -0.175, -0.179, -0.118),  # heel under the hips halfway through it, m
    strike=(0.242, 0.260, 0.272, 0.248, 0.327, 0.285, 0.196),  # pitch of the sole in radians: landing,
    push=(0.726, 0.848, 1.050, 0.827, 0.996, 0.888, 0.681),  # leaving the ground
    trail=(0.864, 1.043, 1.182, 1.492, 1.831, 1.652, 1.538),  # and at its highest
    whip=(0.438, 0.425, 0.540, 0.629, 0.631, 0.664, 0.750),  # parts of the flight: when the heel is highest,
    turn=(0.069, 0.058, 0.001, 0.127, 0.200, 0.191, 0.282),  # when the toe starts to come up
    take=(0.815, 0.896, 0.924, 0.703, 0.654, 0.645, 0.500),  # and how long that takes
    lift=(0.024, 0.000, 0.000, 0.000, 0.070, 0.130, 0.278),  # height of the sole in the air, m
    early=(3.435, 2.209, 2.327, 2.100, 1.275, 1.638, 1.200),
    land=(0.131, 0.188, 0.214, 0.484, 0.416, 0.498, 0.330),
    back=(1.000, 0.937, 1.000, 1.000, 0.825, 0.950, 0.720),  # how much of the speed of the ground the foot has when it lands
    hip=(0.890, 0.889, 0.883, 0.895, 0.894, 0.894, 0.900),  # height of the hips, m
    bob=(0.016, 0.016, 0.024, -0.012, -0.012, -0.012, -0.014),
)


def mix(speed, p=P):
    return {n: np.interp(speed, PACES, v) for n, v in p.items()}


def step(ph, reach, v):
    """Heel ahead of the hips, pitch and height of the sole of one leg, for `reach` meters per radian. PI is the middle of the contact."""
    half = min(0.62 * np.pi, v["open"] / reach)
    s = (ph - np.pi + half) % (2 * np.pi) - half
    x = np.clip((s + half) / (2 * half), 0, 1)
    air = 2 * np.pi - 2 * half
    u = np.clip((s - half) / air, 0, 1)
    # In the air: from behind to ahead, leaving with the speed of the ground and landing with part of it
    ends, w = half * reach, reach * air
    a, b = 2 * ends + w, -w * v["back"] + w
    fly = -ends - w * u + a * u**3 * (u * (6 * u - 15) + 10) + b * u**3 * (-4 + u * (7 - 3 * u))
    z = v["middle"] + np.where(s <= half, -s * reach, fly)
    stand = -v["strike"] * (1 - smooth(x / 0.22)) + v["push"] * np.clip((x - 0.55) / 0.45, 0, 1) ** 2
    # Off the ground the heel keeps on going up for a moment, and the toe comes up before the landing
    swing = v["push"] + (v["trail"] - v["push"]) * hump(np.clip(u / v["whip"], 0, 1)) - (v["push"] + v["strike"]) * smooth((u - v["turn"]) / v["take"])
    n = v["early"]
    lift = v["lift"] * u * (1 - u) ** n * (n + 1) ** (n + 1) / n**n + v["land"] * u * (1 - u)
    return z, np.where(s <= half, stand, swing), lift


def walk(speed, frames, p=P):
    """A loop of the formulas, as `hips` and `rot` of a clip that walks `distance` meters."""
    reach, v = 1 / cadence(speed), mix(speed, p)
    ph = np.linspace(0, 2 * np.pi, frames)
    hips = np.zeros((frames, 3))
    hips[:, 1] = v["hip"] + v["bob"] * np.cos(2 * ph)
    rot = np.tile([0.0, 0, 0, 1], (frames, sk.BONES, 1))
    face = np.array([[0.0, 0, 1]])
    for side, q, t, k, f in ((1, ph, sk.LT, sk.LS, sk.LO), (-1, ph + np.pi, sk.RT, sk.RS, sk.RO)):
        z, pitch, y = step(q, reach, v)
        middle, toe = sole(np.stack([np.full(frames, side * 0.080), y, z], -1), face, pitch)
        rot[:, t], rot[:, k], rot[:, f] = leg_to(hips + [side * sk.HIP_X, 0, 0], face, middle, toe)
    return hips, rot, 2 * np.pi * reach
