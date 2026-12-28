"""Clay golem of Prague, after a photograph of a statue: a dome for a head and no neck, huge round
shoulders, columns for legs, and iron straps with rivets. 6.6 m tall, in 14 stiff parts."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from clay import *
from lab import *

out = start()

# Joints, in the resting pose: standing, with the arms hanging a little open.
PELVIS, CHEST, HEAD = 0, 1, 2
ARM, FORE, FIST, THIGH, SHIN, FOOT = 3, 4, 5, 9, 10, 11  # left side; the right one is 3 more
J = {PELVIS: (0, 2.75, 0), CHEST: (0, 3.15, 0), HEAD: (0, 5.45, 0.22), ARM: (1.62, 4.85, 0), FORE: (1.95, 3.45, 0), FIST: (2.02, 2.15, 0.12), THIGH: (0.66, 2.70, 0), SHIN: (0.72, 1.55, 0.04), FOOT: (0.74, 0.42, 0)}
CLAY, PALE, DEEP = srgb(0x9A6A46), srgb(0xC09A72), srgb(0x3E2616)


def rough(shape, crack=0.085, bump=0.045):
    """Lumps pressed by hand, chips, and cracks as in dry mud."""

    def f(p):
        d = shape(p)
        near = np.abs(d) < 0.35
        q = p[near]
        w = q + 0.16 * np.stack([noise3(q + k * 9.1, 1.6, 2) for k in range(3)], 1)
        a, b = cells(w, 1.05)
        few = np.clip(noise3(q, 0.75, 2) * 2.2 + 0.25, 0, 1)
        lines = np.clip(1 - (b - a) / 0.12, 0, 1) * few
        d[near] += -noise3(q, 1.5, 3) * bump - noise3(q, 6.0, 2) * 0.010 + lines * crack
        return d

    return f


def clay_paint(p, n):
    k = noise(p, 0.9) * 0.6 + noise(p, 5.0, 2) * 0.35
    c = mix(mix(CLAY, DEEP, 0.18 - k * 0.5), PALE, k * 0.9)
    w = p + V((noise(p, 1.6), noise(p + V((9, 9, 9)), 1.6), 0)) * 0.1
    c = mix(c, DEEP, max(0.0, noise(w, 2.7) - 0.22) * 1.5)
    q = np.array([p], np.float32)
    if noise3(q, 0.75, 2)[0] * 2.2 + 0.25 > 0.1:
        a, b = cells(q + 0.16 * np.stack([noise3(q + k * 9.1, 1.6, 2) for k in range(3)], 1), 1.05)
        c = mix(c, DEEP, 0.9 - (b[0] - a[0]) / 0.085)
    damp = max(0.0, 1 - p.y / 1.3)
    c = mix(c, srgb(0x5B4A2E), damp * (0.55 + 0.4 * noise(p, 3)))
    return mix(c, srgb(0x55682F), max(0.0, n.y - 0.25) * max(0.0, noise(p, 1.3) + 0.12) * 1.5)


def iron(p, n):
    k = noise(p, 3) * 0.7 + noise(p, 14, 2) * 0.4
    return mix(srgb(0x4A4745), srgb(0x8A4524), 0.35 + k)


# Shapes
torso = blend(0.45,
    ball((0, 4.55, 0.02), (1.55, 1.15, 1.02)), ball((0, 3.75, 0.12), (1.22, 1.05, 0.98)),
    both(ball((0.62, 4.72, 0.48), (0.78, 0.58, 0.55))), both(ball((1.05, 5.05, -0.12), (0.72, 0.55, 0.66))), ball((0, 4.75, -0.50), (1.15, 0.85, 0.62)))
torso = carve(0.12, torso, limb((0, 4.55, 1.12), (0, 5.05, 1.02), 0.09, 0.05), ball((0, 3.62, 1.13), (0.10, 0.10, 0.10)))
pelvis = blend(0.35, ball((0, 2.92, 0), (1.12, 0.62, 0.86)), both(ball((0.55, 2.62, 0), (0.60, 0.50, 0.68))))
head = blend(0.16,
    ball((0, 5.98, 0.18), (0.60, 0.66, 0.62)), brick((0, 5.62, 0.30), (0.50, 0.30, 0.44), 0.2),
    both(limb((0.05, 5.99, 0.80), (0.46, 6.06, 0.58), 0.135, 0.11)), limb((0, 5.98, 0.80), (0, 5.72, 0.93), 0.085, 0.135),
    both(ball((0.33, 5.68, 0.64), (0.19, 0.16, 0.16))), limb((-0.22, 5.44, 0.72), (0.22, 5.44, 0.72), 0.13, 0.13), both(ball((0.60, 5.82, 0.14), (0.09, 0.18, 0.13))))
head = carve(0.05, head, both(ball((0.24, 5.86, 0.80), (0.15, 0.085, 0.16))), limb((-0.27, 5.535, 0.90), (0.27, 5.535, 0.90), 0.034, 0.034), both(limb((0.10, 6.42, 0.62), (0.16, 6.22, 0.74), 0.02, 0.02)))
upper = blend(0.30, ball((1.72, 4.92, 0), (0.74, 0.72, 0.74)), limb((1.78, 4.6, 0), (1.95, 3.55, 0), 0.52, 0.41), ball((1.86, 4.2, 0.18), (0.42, 0.55, 0.42)))
fore = blend(0.30, ball((1.95, 3.42, 0), 0.44), limb((1.98, 3.15, 0.02), (2.02, 2.35, 0.1), 0.56, 0.46), ball((2.02, 3.0, 0.02), (0.60, 0.55, 0.60)))
palm = blend(0.18, brick((2.02, 1.72, 0.10), (0.42, 0.44, 0.52), 0.24), limb((2.02, 2.25, 0.12), (2.02, 1.95, 0.1), 0.40, 0.42), both(ball((2.36, 1.98, 0.10), (0.14, 0.16, 0.46))))
inner = grow(palm, -0.085)
gaps = [lambda p, z=z: np.maximum(np.maximum(np.abs(p[:, 2] - z) - 0.028, p[:, 1] - 1.98), -inner(p)) for z in (-0.16, 0.10, 0.36)]
fist = blend(0.06, carve(0.07, palm, *gaps), limb((1.78, 2.02, 0.52), (1.60, 1.62, 0.44), 0.18, 0.15))
thigh = blend(0.3, ball((0.68, 2.55, 0), (0.60, 0.62, 0.66)), limb((0.68, 2.4, 0), (0.72, 1.62, 0.03), 0.60, 0.48))
shin = blend(0.22, ball((0.72, 1.55, 0.14), (0.45, 0.42, 0.46)), limb((0.73, 1.3, 0.02), (0.74, 0.55, 0), 0.55, 0.50), ball((0.73, 1.08, -0.16), (0.52, 0.52, 0.48)))
foot = blend(0.14, brick((0.76, 0.24, 0.20), (0.50, 0.25, 0.72), 0.2), ball((0.74, 0.42, -0.05), (0.52, 0.36, 0.54)), *[ball((0.42 + k * 0.23, 0.20, 0.92 - 0.025 * k * k), (0.15, 0.17, 0.19)) for k in range(4)])
floor_ = lambda p: 0.004 - p[:, 1]
foot = carve(0.03, foot, lambda p: p[:, 1] - 0.004)

pieces = []


def add(part, bm, paint=clay_paint, mat="rock", smooth=60, side=False, ao=1.0):
    p = Piece(bm, paint=paint, mat=mat, node="LabGolem", part=part, smooth=smooth, ao=ao)
    pieces.append(p)
    if side:
        q = p.mirror()
        q.part = part + 3
        pieces.append(q)


STEP = 0.034
add(CHEST, mesh(rough(torso), (-2, 2.5, -1.35), (2, 5.9, 1.4), STEP, 6400))
add(PELVIS, mesh(rough(pelvis), (-1.4, 1.8, -1.1), (1.4, 3.7, 1.1), STEP, 2400))
add(HEAD, mesh(rough(head, 0.014, 0.018), (-0.9, 5.1, -0.7), (0.9, 6.9, 1.3), 0.020, 5000))
add(ARM, mesh(rough(upper), (0.8, 3.0, -0.95), (2.7, 5.9, 0.95), STEP, 1900), side=True)
add(FORE, mesh(rough(fore), (1.2, 1.8, -0.8), (2.8, 4.0, 0.9), STEP, 2300), side=True)
add(FIST, mesh(rough(fist, 0.012, 0.02), (1.3, 1.1, -0.75), (2.6, 2.7, 1.0), 0.026, 2000), side=True)
add(THIGH, mesh(rough(thigh), (0, 1.0, -0.9), (1.5, 3.3, 0.9), STEP, 1900), side=True)
add(SHIN, mesh(rough(shin), (0, 0, -0.9), (1.5, 2.1, 0.9), STEP, 2000), side=True)
add(FOOT, mesh(rough(foot, 0.016, 0.02), (0, -0.1, -0.8), (1.5, 0.95, 1.3), 0.028, 1900), side=True)

# Eyes: two small lights at the bottom of the sockets
for s in (-1, 1):
    eye = bmesh.new()
    bmesh.ops.create_icosphere(eye, subdivisions=2, radius=0.062)
    pieces.append(Piece(eye.copy(), color=(1.0, 0.62, 0.16), mat="resin.glow", node="LabGolem", part=HEAD, ao=0).move((s * 0.235, 5.862, 0.700)))


def strap(part, shape, path, up, wide, side=False, rivets=0, thick=0.05, buckle=None):
    """An iron band that hugs `shape`: each point of the loop is pushed out until it touches it.

    `path(a)` gives a center and the direction in which the angle `a` looks; `up` is its width."""
    n, bm, rings = 72, bmesh.new(), []
    up = np.array(V(up).normalized(), np.float32)

    def touch(at, d):
        t = np.linspace(2.6, 0.0, 261, dtype=np.float32)
        v = shape(at + d * t[:, None])
        hit = np.argmax(v < 0)
        return t[hit] if (v < 0).any() else 0.4

    reach = []
    for i in range(n):
        at, d = path(math.tau * i / n)
        at, d = np.array(at, np.float32), np.array(d, np.float32)
        reach.append((at, d, max(touch(at + up * w, d) for w in (-wide, 0, wide))))
    r = np.array([x[2] for x in reach])
    r = np.maximum(r, sum(np.roll(r, k) for k in range(-1, 2)) / 3)
    r = sum(np.roll(r, k) for k in range(-1, 2)) / 3 + 0.004
    for (at, d, _), k in zip(reach, r):
        rings.append([bm.verts.new((at + d * (k + o) + up * w).tolist()) for o, w in ((-0.05, -wide), (thick * 0.7, -wide), (thick, -wide * 0.8), (thick, wide * 0.8), (thick * 0.7, wide), (-0.05, wide))])
    for a, b in zip(rings, rings[1:] + rings[:1]):
        for k in range(5):
            bm.faces.new((a[k], a[k + 1], b[k + 1], b[k]))
    outward(bm)
    add(part, bm, iron, "gunmetal", 30, side)
    for i in range(rivets):
        k = round((i + 0.5) * n / rivets) % n
        at, d, _ = reach[k]
        for w in (-0.5, 0.5) if wide > 0.13 else (0,):
            c = at + d * (r[k] + thick - 0.01) + up * wide * w
            add(part, lathe([(0, 0.052), (0.018, 0.050), (0.040, 0.030), (0.048, 0.0)], c.tolist(), (c + d).tolist(), 8, False), iron, "gunmetal", 50, side)
    if buckle is not None:
        at, d, _ = reach[buckle]
        c = at + d * (r[buckle] + thick)
        q = Matrix.Translation(V(c.tolist())) @ V(d.tolist()).to_track_quat("Z", "Y").to_matrix().to_4x4()
        frame = boolean(box((wide * 2.7, wide * 2.9, 0.09), round_=0.02), box((wide * 1.5, wide * 1.7, 0.5)))
        frame.transform(q)
        add(part, frame, iron, "gunmetal", 30, side)


ring = lambda c, tilt=0.0: (lambda a: (c, (math.sin(a) * math.cos(tilt), math.sin(a) * math.sin(tilt), math.cos(a))))
strap(PELVIS, blend(0.3, pelvis, torso), ring((0, 3.10, 0)), (0, 1, 0), 0.17, rivets=14, buckle=0)
lean = math.radians(-42)
strap(CHEST, torso, ring((0, 4.32, 0), lean), (-math.sin(lean), math.cos(lean), 0), 0.17, rivets=12)
strap(FORE, fore, ring((2.0, 2.62, 0.06)), (0, 1, 0), 0.20, side=True, rivets=9)
strap(SHIN, shin, ring((0.735, 0.74, 0)), (0, 1, 0), 0.13, side=True, rivets=8)

pivots = {}
for part, at in J.items():
    pivots["LabGolem", part] = at
    if part >= 3:
        pivots["LabGolem", part + 3] = (-at[0], at[1], at[2])
write(out / "golem.glb", pieces, pivots, reach=0.9, dark=0.22)
