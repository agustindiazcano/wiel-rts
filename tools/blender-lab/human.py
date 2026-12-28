"""Marble athlete in contrapposto, after photographs of the Doryphoros of Naples, with a cloth
around the hips. 1.95 m tall over its plinth."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from clay import *
from figure import *
from lab import *

out = start()
U = 0.10  # height of the plinth

J = {k: V(v) + V((0, U, 0)) for k, v in dict(
    hipR=(-0.098, 0.985, 0.0), kneeR=(-0.112, 0.535, 0.030), ankleR=(-0.105, 0.086, -0.015),
    hipL=(0.095, 0.955, 0.0), kneeL=(0.160, 0.530, 0.085), ankleL=(0.205, 0.150, -0.150),
    neck=(0.004, 1.600, -0.022), shoulderR=(-0.200, 1.492, -0.018), elbowR=(-0.262, 1.185, -0.060), wristR=(-0.290, 0.925, 0.030),
    shoulderL=(0.204, 1.522, -0.018), elbowL=(0.290, 1.228, -0.050), wristL=(0.262, 1.370, 0.165)).items()}
D = lambda a, b: (J[b] - J[a]).length

T = Matrix.Translation(V((0, U, 0)))
trunk = blend(0.055,
    ball((0.006, 1.345, -0.004), (0.150, 0.195, 0.104)), ball((0.002, 1.130, 0.000), (0.138, 0.170, 0.092)), ball((0, 0.985, -0.004), (0.150, 0.110, 0.100)),
    both(ball((0.118, 1.300, -0.030), (0.052, 0.150, 0.062))), both(limb((0.035, 1.590, -0.036), (0.165, 1.518, -0.026), 0.036, 0.032)), both(ball((0.070, 0.930, -0.066), (0.072, 0.080, 0.062))))
trunk = blend(0.032, trunk,
    both(ball((0.078, 1.425, 0.062), (0.092, 0.062, 0.030))), ball((0, 1.425, 0.058), (0.110, 0.060, 0.030)), ball((0, 1.33, 0.050), (0.120, 0.12, 0.040)), both(ball((0.112, 1.075, 0.018), (0.042, 0.045, 0.062))),
    *[both(ball((0.031, y, z), (0.030, 0.029, 0.017))) for y, z in ((1.262, 0.0835), (1.200, 0.0815), (1.140, 0.0790))], ball((0, 1.075, 0.072), (0.052, 0.055, 0.020)),
    both(limb((0.012, 1.505, 0.052), (0.150, 1.535, 0.010), 0.011, 0.012)), both(limb((0.062, 1.262, 0.082), (0.118, 1.225, 0.052), 0.012, 0.012)), both(ball((0.065, 1.44, -0.082), (0.062, 0.080, 0.028))))
trunk = carve(0.010, trunk, limb((0, 1.46, 0.112), (0, 1.12, 0.106), 0.006, 0.004), ball((0, 1.098, 0.098), (0.006, 0.008, 0.010)), limb((0, 1.50, -0.112), (0, 1.05, -0.100), 0.010, 0.008))
trunk = placed(T, trunk)

arms = blend(0.03,
    placed(bone(J["shoulderR"], J["elbowR"], (0, 0, 1)), upper_arm(D("shoulderR", "elbowR"))), placed(bone(J["elbowR"], J["wristR"], (0, 0, 1)), forearm(D("elbowR", "wristR"))),
)
arm_l = blend(0.022, placed(bone(J["shoulderL"], J["elbowL"], (0, 0, 1)), upper_arm(D("shoulderL", "elbowL"), 1.04)), placed(bone(J["elbowL"], J["wristL"], (0, 1, 0)), forearm(D("elbowL", "wristL"))))
legs = [blend(0.035, placed(bone(J["hip" + s], J["knee" + s], (0, 0, 1)), thigh(D("hip" + s, "knee" + s))), placed(bone(J["knee" + s], J["ankle" + s], (0, 0, 1)), shin(D("knee" + s, "ankle" + s)))) for s in "RL"]
neck = placed(Matrix.Translation(J["neck"]), limb((0, -0.05, -0.012), (0, 0.10, -0.010), 0.062, 0.056))
flesh = blend(0.045, trunk, legs[0], legs[1], neck, arms, arm_l)

look = Matrix.Translation(J["neck"]) @ rot("y", -30) @ rot("x", 7) @ rot("z", 3)
face = skull(open_=0.9)


def curls(p):
    """Short locks that turn around the crown."""
    q = p - A(0, 0.19, -0.02)
    a = np.arctan2(q[:, 0], q[:, 2])
    w = noise3(p, 34, 2) * 1.9
    return np.maximum(0, np.sin(a * 13 + p[:, 1] * 165 + w * 2.3)) * 0.0040 + noise3(p, 60, 2) * 0.0016


cap = blend(0.02, ball((0, 0.182, -0.016), (0.0830, 0.0900, 0.1045)), ball((0, 0.12, -0.060), (0.060, 0.055, 0.050)))


def hair(p):
    x, y, z = p.T
    front = 0.212 - 0.006 * np.cos(x * 90)  # over the forehead, down in front of the ears and to the nape
    edge = np.where(z > 0.030, front - np.clip(np.abs(x) - 0.052, 0, 1) * 5.5, 0.135 + (z - 0.030) * 0.95)
    edge = np.where(z > 0.030, np.maximum(edge, 0.120), np.maximum(edge, 0.050))
    return np.maximum(cap(p) - curls(p), (edge - y) * 0.7)


head = placed(look, blend(0.003, face, hair))

STONE, SHADE, STAIN = srgb(0xC4C0B6), srgb(0x918E86), srgb(0xA08558)


def marble(p, n):
    vein = abs(noise((p.x * 2 + noise(p, 3) * 0.7, p.y * 1.2, p.z * 2), 2.6, 4))
    c = mix(STONE, SHADE, max(0.0, 1 - vein * 16) * 0.42 + max(0.0, noise(p, 3)) * 0.25)
    return mix(c, STAIN, max(0.0, noise(p, 1.7) + 0.25 - (p.y - U) * 0.9) * 0.75)


pieces = []


def add(bm, smooth=70, paint=marble, ao=1.0):
    pieces.append(Piece(bm, paint=paint, mat="stone.marble", node="LabHuman", smooth=smooth, ao=ao))


add(mesh(flesh, (-0.40, U + 0.04, -0.32), (0.42, U + 1.665, 0.30), 0.0055, 15000))
add(mesh(lambda p: np.maximum(head(p), (U + 1.60) - p[:, 1]), (-0.16, U + 1.58, -0.19), (0.17, U + 1.90, 0.16), 0.0021, 13000))

turn = lambda e, w, face_: Matrix.Translation(J[w]) @ bone(J[e], J[w], face_).to_3x3().to_4x4()
right = placed(turn("elbowR", "wristR", (1, 0, -0.1)), hand((28, 42, 30), 3, (22, 45, 22), 5))
add(mesh(right, tuple(J["wristR"] + V((-0.13, -0.24, -0.13))), tuple(J["wristR"] + V((0.13, 0.05, 0.13))), 0.0026, 3200))
left = placed(turn("elbowL", "wristL", (-0.5, 0.2, -1)), mirrored(hand((48, 62, 40), 2, (30, 60, 30), 4)))
add(mesh(left, tuple(J["wristL"] - V((0.17, 0.12, 0.13))), tuple(J["wristL"] + V((0.17, 0.22, 0.20))), 0.0026, 3200))
add(mesh(placed(Matrix.Translation(J["ankleR"]) @ rot("y", -14), blend(0.02, mirrored(foot()), limb((0, 0.09, 0), (0, 0, 0), 0.036, 0.035))), (-0.26, U - 0.02, -0.14), (0.02, U + 0.22, 0.24), 0.0030, 2600))
add(mesh(placed(Matrix.Translation(J["ankleL"]) @ rot("y", 22) @ rot("x", 26), blend(0.02, foot(), limb((0, 0.09, 0), (0, 0, 0), 0.036, 0.035))), (0.05, U - 0.02, -0.28), (0.42, U + 0.28, 0.12), 0.0030, 2600))

# The cloth: it hangs from the hips over both thighs, with folds
core = blend(0.16, placed(T, ball((0, 0.985, -0.004), (0.158, 0.120, 0.110))), *legs)


def cloth(p):
    q = p - A(0, U, 0)
    a = np.arctan2(q[:, 0], q[:, 2])
    fall = np.clip((1.02 - q[:, 1]) / 0.30, 0, 1)
    folds = np.sin(a * 17 + noise3(q, 5, 2) * 3.2) * 0.0075 * (0.35 + fall) + np.sin(a * 7 + 1) * 0.008 * fall
    d = core(p) - 0.017 - 0.026 * fall - folds
    hem = 0.700 + 0.030 * np.sin(a * 2 + 0.6) - q[:, 1]
    d = np.maximum(d, hem)
    d = np.maximum(d, q[:, 1] - 1.030 - 0.25 * q[:, 0] * 0.12)
    belt = np.maximum(core(p) - 0.030 - 0.005 * np.sin(q[:, 1] * 420 + a * 6), np.abs(q[:, 1] - 1.012) - 0.026)
    return np.minimum(d, belt)


add(mesh(cloth, (-0.36, U + 0.64, -0.28), (0.40, U + 1.08, 0.30), 0.0045, 8000))
knot = blend(0.02, ball((0.10, 1.0, 0.115), (0.030, 0.028, 0.024)), limb((0.105, 0.985, 0.125), (0.125, 0.80, 0.150), 0.020, 0.034, (1, 1, 0.55)), limb((0.09, 0.985, 0.125), (0.075, 0.84, 0.150), 0.018, 0.028, (1, 1, 0.55)))
add(mesh(lambda p: knot(p - A(0, U, 0)) - np.sin(p[:, 0] * 420) * 0.0022, (0.0, U + 0.72, 0.04), (0.20, U + 1.06, 0.21), 0.0036, 2200))

# Trunk of a tree behind the straight leg, the strut of the hand and the plinth
bark = limb((-0.215, 0.0, -0.10), (-0.165, 0.64, -0.075), 0.088, 0.050)
add(mesh(lambda p: bark(p - A(0, U, 0)) - noise3(p * A(1, 0.35, 1), 26, 3) * 0.009 - np.sin(p[:, 1] * 90 + noise3(p, 9, 2) * 3) * 0.0022, (-0.36, U - 0.03, -0.24), (-0.05, U + 0.72, 0.05), 0.0065, 2600))
add(tube([J["wristR"] + V((0.018, 0, -0.01)), J["wristR"] + V((0.10, 0.0, -0.02))], 0.016, 4), 30)
plinth = blend(0.02, brick((0, U / 2, -0.02), (0.44, U / 2, 0.36), 0.012))
add(mesh(lambda p: plinth(p) - noise3(p, 18, 3) * 0.003, (-0.48, -0.03, -0.42), (0.48, U + 0.03, 0.38), 0.011, 1200), 50)
write(out / "human.glb", pieces, reach=0.12, dark=0.30)
