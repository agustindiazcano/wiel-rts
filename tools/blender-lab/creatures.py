"""The tyrannosaurus and the alien of the hives. The first follows skeletons and restorations of the real
animal; the second is ours: the body of an ant that stands up, with a head of its own.

    blender -b --factory-startup -P tools/blender-lab/creatures.py -- assets/models/creatures [rex alien raptor]

A node `Name.partN` gives its vertices the part N: `anim_beast.wgsl` and `anim_xeno.wgsl` move them, and
the joints written here are also there."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from clay import *
from lab import *

out = start()
only = sys.argv[sys.argv.index("--") + 2 :]
c3 = lambda h: np.array(srgb(h), np.float32)
pieces = []


def fold(p, k, seed=0.0):
    """Wrinkles of thick skin: noise that is sharp in its valleys."""
    return np.abs(noise3(p + seed, k, 2))


def add(node, part, bm, paint, mat, smooth=60, both_=None, ao=1.0):
    """`paint(points, normals)` for all of them at once. `both_` is the part of the mirrored one."""
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.normal_update()

    # All the colors at once; the writer asks for them by their place
    key = lambda q: (round(q[0] * 1e5), round(q[1] * 1e5), round(q[2] * 1e5))
    colors = paint(np.array([v.co for v in bm.verts], np.float32), np.array([v.normal for v in bm.verts], np.float32))
    known = {key(v.co): tuple(c) for v, c in zip(bm.verts, colors.tolist())}
    one = lambda q, _: known[key(q)]
    p = Piece(bm, mat=mat, node=f"{node}.part{part}", smooth=smooth, paint=one, ao=ao)
    pieces.append(p)
    if both_ is not None:
        q = p.mirror()
        q.node = f"{node}.part{both_}"
        q.paint = lambda a, n: one((-a[0], a[1], a[2]), n)
        pieces.append(q)


def spike(a, b, r, bow=(0, 0, 0), sides=6, rows=3):
    """A curved cone: teeth, claws and spines."""
    a, b, bow = V(a), V(b), V(bow)
    pts = [a.lerp(b, t) + bow * (4 * t * (1 - t)) for t in (i / rows for i in range(rows + 1))]
    bm, rings, side = bmesh.new(), [], None
    for i, p in enumerate(pts[:-1]):
        along = (pts[i + 1] - p).normalized()
        side = (along.orthogonal() if side is None else side - along * side.dot(along)).normalized()
        up = along.cross(side)
        k = r * (1 - i / rows) ** 0.75
        rings.append([bm.verts.new(p + (side * math.cos(t) + up * math.sin(t)) * k) for t in (math.tau * j / sides for j in range(sides))])
    tip = bm.verts.new(pts[-1])
    for p, n in zip(rings, rings[1:]):
        for j in range(sides):
            bm.faces.new((p[j], p[(j + 1) % sides], n[(j + 1) % sides], n[j]))
    for j in range(sides):
        bm.faces.new((rings[-1][j], rings[-1][(j + 1) % sides], tip))
    bm.faces.new(rings[0][::-1])
    outward(bm)
    return bm


def chain(points, k=0.03, flat=(1, 1, 1)):
    """Limbs one after another through (x, y, z, radius)."""
    return blend(k, *[limb(a[:3], b[:3], a[3], b[3], flat) for a, b in zip(points, points[1:])])


plain = lambda c: (lambda p, n: np.broadcast_to(c, p.shape) * (1 + noise3(p, 30, 2)[:, None] * 0.12))


# ---------------------------------------------------------------------------------------------- Tyrannosaurus
def rex():
    trunk = blend(0.10, ball((0, 1.00, -0.05), (0.190, 0.250, 0.34)), ball((0, 0.975, 0.30), (0.215, 0.270, 0.34)), ball((0, 1.045, 0.60), (0.158, 0.205, 0.22)),
        chain([(0, 1.12, 0.62, 0.160), (0, 1.25, 0.80, 0.140), (0, 1.365, 0.94, 0.128), (0, 1.405, 1.09, 0.112)], 0.05),
        chain([(0, 1.05, -0.22, 0.190), (0, 1.045, -0.60, 0.150), (0, 1.025, -1.10, 0.098), (0, 1.015, -1.65, 0.054), (0, 1.045, -2.36, 0.012)], 0.05, (0.86, 1, 1)))
    spine = both(lambda p: 9 + 0 * p[:, 0])

    def body(p):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        d = trunk(p)
        # Muscles of the neck, ribs under the skin, folds of the belly and of the throat
        d = d - 0.006 * np.cos(z * 58) * np.exp(-(((z - 0.34) / 0.20) ** 2)) * np.exp(-(((y - 1.00) / 0.13) ** 2))
        d = d + fold(p * A(1, 0.45, 2.2), 11) * 0.012 * np.clip((z - 0.45) / 0.3, 0, 1) + fold(p * A(1, 1, 1.4), 15, 3) * 0.006
        d = d - 0.014 * np.exp(-((x / 0.022) ** 2)) * (y > 1.05) * (0.55 + 0.45 * np.cos(z * 75))  # the ridge of the back
        return d

    HIDE, DARK, BELLY, PINK = c3(0x6F5E45), c3(0x3A2E22), c3(0xA3926F), c3(0x8E4A47)

    def hide(p, n):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        up = np.clip(0.5 + n[:, 1] * 0.5, 0, 1)
        c = BELLY + (HIDE - BELLY) * np.clip(up * 1.9 - 0.35, 0, 1)[:, None]
        # Broken stripes over the back, blotches on the sides
        wave = np.sin(z * 21 + noise3(p, 3.2, 2) * 3.4 + x * 5)
        stripe = np.clip(wave * 2.2 - 0.5, 0, 1) * np.clip(up * 2.4 - 1.0, 0, 1)
        c = c + (DARK - c) * (stripe * 0.80)[:, None]
        c = c * (1 + noise3(p, 9, 3)[:, None] * 0.20 + noise3(p, 70, 2)[:, None] * 0.16)
        return c * (1 - 0.35 * (1 - np.clip(fold(p * A(1, 0.45, 2.2), 11) * 5, 0, 1)) * np.clip((z - 0.45) / 0.3, 0, 1))[:, None]

    add("Rex", 116, mesh(body, (-0.36, 0.60, -2.42), (0.36, 1.60, 1.16), 0.0135, 8200), hide, "skin")

    # The skull: wide behind, so that both eyes look ahead, and a deep snout
    skull_ = blend(0.045, brick((0, 1.425, 1.115), (0.094, 0.078, 0.100), 0.05), brick((0, 1.392, 1.300), (0.060, 0.060, 0.165), 0.045), ball((0, 1.386, 1.440), (0.058, 0.060, 0.060)), both(ball((0.076, 1.385, 1.075), (0.038, 0.070, 0.080))), limb((0, 1.41, 1.06), (0, 1.35, 0.99), 0.100, 0.085))
    skull_ = blend(0.020, skull_, both(ball((0.068, 1.492, 1.165), (0.022, 0.018, 0.048))), chain([(0, 1.468, 1.20, 0.016), (0, 1.452, 1.44, 0.014)]))
    skull_ = carve(0.012, skull_, both(ball((0.098, 1.455, 1.195), 0.020)), both(ball((0.045, 1.425, 1.488), (0.010, 0.008, 0.012))), both(ball((0.082, 1.415, 1.275), (0.018, 0.020, 0.045))))
    lip = lambda z: 1.322 + np.clip(z - 1.12, 0, 1) * 0.020 - 0.010 * np.sin(np.clip((z - 1.12) / 0.36, 0, 1) * math.pi * 2)
    throat_ = blend(0.03, brick((0, 1.330, 1.26), (0.036, 0.022, 0.20), 0.015), ball((0, 1.33, 1.13), (0.050, 0.030, 0.06)))

    def head(p):
        z = p[:, 2]
        d = skull_(p) + fold(p, 24, 1) * 0.0055 - np.clip(noise3(p, 60, 1), 0, 1) * 0.0040 * (p[:, 1] > 1.41)
        d = np.maximum(d, np.where(z > 1.10, lip(z) - p[:, 1], -9))
        return np.maximum(d, -throat_(p))

    def head_paint(p, n):
        c = hide(p, n)
        y, z, x = p[:, 1], p[:, 2], np.abs(p[:, 0])
        c = c + (c3(0x5B3325) - c) * (np.clip((y - 1.44) / 0.04, 0, 1) * 0.45)[:, None]
        c = c * (1 - 0.35 * np.clip(noise3(p, 60, 1), 0, 1))[:, None]
        inside = (n[:, 1] < -0.3) & (y < 1.372) & (x < 0.046) & (z > 1.06) & (z < 1.440) | (throat_(p) < 0.002) & (z < 1.445)
        c = np.where(inside[:, None], PINK * (1 + noise3(p, 40, 2)[:, None] * 0.25), c)
        ring = np.linalg.norm(p * A(0, 1, 1) + x[:, None] * A(1, 0, 0) - A(0.090, 1.455, 1.195), axis=1) < 0.024
        return np.where(ring[:, None], DARK * 0.6, c)

    add("Rex", 117, mesh(head, (-0.17, 1.26, 0.98), (0.17, 1.54, 1.53), 0.0068, 4600), head_paint, "skin")

    low = blend(0.028, both(chain([(0.074, 1.318, 1.060, 0.040), (0.066, 1.292, 1.20, 0.036), (0.045, 1.290, 1.40, 0.028)])), ball((0, 1.290, 1.435), (0.050, 0.029, 0.048)), brick((0, 1.276, 1.25), (0.050, 0.012, 0.17), 0.010))
    cheek = both(ball((0.078, 1.335, 1.110), (0.012, 0.050, 0.042)))
    tongue = blend(0.02, ball((0, 1.300, 1.24), (0.030, 0.014, 0.14)), ball((0, 1.303, 1.36), (0.024, 0.010, 0.04)))

    def jaw(p):
        d = blend(0.012, low, cheek)(p) + fold(p, 24, 2) * 0.004
        d = np.maximum(d, np.where(p[:, 2] > 1.135, p[:, 1] - lip(p[:, 2]) + 0.004, -9))
        d = np.maximum(d, -blend(0.02, brick((0, 1.325, 1.27), (0.034, 0.028, 0.17), 0.02), ball((0, 1.33, 1.12), (0.05, 0.03, 0.05)))(p))
        return np.minimum(d, tongue(p))

    def jaw_paint(p, n):
        c = hide(p, n * A(1, 0.2, 1)) * 1.05
        wet = (tongue(p) < 0.004) | ((np.abs(p[:, 0]) < 0.036) & (p[:, 1] > 1.284) & (n[:, 1] > 0.1) & (p[:, 2] < 1.440)) | (cheek(p) < 0.003) & (p[:, 1] > 1.322)
        c = np.where(wet[:, None], PINK * (1 + noise3(p, 40, 2)[:, None] * 0.2), c)
        return np.where((tongue(p) < 0.004)[:, None], c3(0xA9605B) * (1 - 0.3 * (np.abs(p[:, 0]) < 0.003))[:, None], c)

    add("Rex", 118, mesh(jaw, (-0.14, 1.22, 1.00), (0.14, 1.41, 1.50), 0.0062, 2900), jaw_paint, "skin")

    def tooth(p, n):
        root = np.clip(np.abs(p[:, 1] - 1.312) / 0.05, 0, 1)[:, None]
        return c3(0x8A7650) + (c3(0xD9CFB2) - c3(0x8A7650)) * np.clip(root * 1.6, 0, 1)

    # Teeth like bananas: the largest, in the middle of the upper jaw
    side_x = lambda z: 0.058 * (1 - max(0.0, (z - 1.40) / 0.085) ** 2) ** 0.5 if z < 1.485 else 0.0
    for i in range(12):
        z = 1.165 + i * 0.0268
        x, size = side_x(z) - 0.007, (0.024, 0.030, 0.036, 0.042, 0.047, 0.050, 0.044, 0.048, 0.041, 0.034, 0.028, 0.024)[i]
        add("Rex", 117, spike((x, 1.334, z), (x * 0.97, 1.334 - size, z - 0.008), 0.0078, (0, 0, 0.004), 6, 3), tooth, "resin", both_=117, ao=0.4)
    for i in range(11):
        z = 1.180 + i * 0.0265
        x, size = side_x(z) * 0.80 - 0.005, (0.018, 0.022, 0.027, 0.031, 0.034, 0.034, 0.031, 0.030, 0.028, 0.026, 0.024)[i]
        add("Rex", 118, spike((x, 1.300, z), (x * 0.98, 1.304 + size, z - 0.005), 0.0068, (0, 0, 0.003), 6, 3), tooth, "resin", both_=118, ao=0.4)
    eye = bmesh.new()
    bmesh.ops.create_uvsphere(eye, u_segments=14, v_segments=10, radius=0.0150, matrix=Matrix.Translation(V((0.0820, 1.4555, 1.1955))) @ rot("y", 62))

    def eye_paint(p, n):
        d = V((math.sin(math.radians(62)), 0, math.cos(math.radians(62))))
        a = n @ np.array(d, np.float32)
        slit = np.abs(n @ np.array(d.cross(V((0, 1, 0))), np.float32)) < 0.16
        return np.where((a > 0.62)[:, None], np.where(slit[:, None], c3(0x050403), c3(0xC98A1E)), c3(0x120B06))

    add("Rex", 117, eye, eye_paint, "resin", both_=117, ao=0.3)

    # Legs, from the hip to the claws
    HIPJ, KNEE, ANKLE, FOOT = (0.165, 0.98, 0.0), (0.195, 0.62, 0.20), (0.200, 0.300, -0.075), (0.202, 0.070, 0.045)
    toes = [(0.128, 0.026, 0.190), (0.204, 0.026, 0.232), (0.280, 0.026, 0.185)]
    leg_ = blend(0.06, ball((0.165, 0.900, 0.030), (0.108, 0.250, 0.195)), chain([(0.180, 0.80, 0.09, 0.105), (*KNEE, 0.070)], 0.05), chain([(*KNEE, 0.066), (0.200, 0.50, 0.095, 0.074), (0.202, 0.38, -0.015, 0.046), (*ANKLE, 0.038)], 0.04))
    foot_ = blend(0.022, chain([(*ANKLE, 0.041), (0.201, 0.18, -0.012, 0.033), (*FOOT, 0.042)], 0.02), *[chain([(*FOOT, 0.034), ((FOOT[0] + t[0]) / 2, 0.050, (FOOT[2] + t[2]) / 2, 0.032), (*t, 0.022)], 0.012) for t in toes], limb((0.17, 0.10, -0.01), (0.145, 0.055, -0.045), 0.015, 0.010))

    def leg(p):
        d = blend(0.03, leg_, foot_)(p) + fold(p * A(1, 1.5, 1), 17, 4) * 0.007
        d = d - np.clip(np.cos(p[:, 1] * 260), 0, 1) * 0.0022 * (p[:, 1] < 0.30) * (p[:, 2] > 0)  # broad scales in front
        return np.maximum(d, 0.002 - p[:, 1])

    def leg_paint(p, n):
        c = hide(p, n * A(1, 0.4, 1) + A(0, 0.25, 0))
        return c + (DARK - c) * (np.clip((0.42 - p[:, 1]) / 0.35, 0, 1) * 0.55)[:, None]

    add("Rex", 120, mesh(leg, (0.02, -0.01, -0.20), (0.33, 1.16, 0.28), 0.0095, 3000), leg_paint, "skin", both_=119)
    for t in toes:
        d = (V(t) - V(FOOT)).normalized()
        add("Rex", 120, spike(V(t) + V((0, 0.006, 0)), V(t) + V((d.x * 0.075, -0.021, d.z * 0.075)), 0.019, (0, 0.008, 0), 7, 3), plain(c3(0x1D1813)), "resin", both_=119)

    # Two tiny arms with two fingers
    arm_ = blend(0.02, chain([(0.125, 0.985, 0.665, 0.052), (0.158, 0.880, 0.640, 0.030), (0.150, 0.838, 0.735, 0.021)], 0.02), limb((0.150, 0.838, 0.735), (0.135, 0.812, 0.790), 0.014, 0.010), limb((0.150, 0.838, 0.735), (0.165, 0.808, 0.780), 0.014, 0.010))
    add("Rex", 121, mesh(lambda p: arm_(p) + fold(p, 30) * 0.004, (0.05, 0.78, 0.56), (0.24, 1.06, 0.82), 0.007, 560), hide, "skin", both_=121)
    for t, e in (((0.135, 0.812, 0.790), (0.128, 0.778, 0.812)), ((0.165, 0.808, 0.780), (0.168, 0.774, 0.802))):
        add("Rex", 121, spike(t, e, 0.009, (0, 0, 0.007), 6, 3), plain(c3(0x1D1813)), "resin", both_=121)


# ---------------------------------------------------------------------------------------------- Dromaeosaur
def raptor():
    # Rig attachment centers are the existing game coordinates, not a new skeleton.
    # Blender builds without the optional OpenVDB Python binding use a
    # deterministic, dependency-free tetrahedral isosurface only for this model.
    try:
        import openvdb
    except ModuleNotFoundError as e:
        if e.name != "openvdb":
            raise
        from raptor_tetra import tetra_mesh
        surface = tetra_mesh
    else:
        surface = mesh
    N = "Raptor"
    HIDE, DARK, BELLY, QUILL = c3(0x8F805B), c3(0x3C3126), c3(0xC4B28C), c3(0x594B38)
    def hide(p, n):
        up = np.clip(n[:, 1] * .8 + .5, 0, 1)
        c = BELLY + (HIDE - BELLY) * up[:, None]
        wave = np.sin(p[:, 2] * 17 + noise3(p, 4, 2) * 2.7)
        bands = np.clip(wave * 1.7 - .35, 0, 1) * np.clip(up * 2.2 - .8, 0, 1)
        return (c + (DARK - c) * (.66 * bands)[:, None]) * (1 + noise3(p, 32, 2)[:, None] * .16)

    trunk = blend(.065, ball((0, 1.06, .01), (.247, .280, .48)),
        ball((0, 1.06, .34), (.215, .257, .39)),
        ball((0, 1.085, .55), (.156, .189, .22)),
        chain([(0,1.16,.62,.142),(0,1.30,.80,.105),(0,1.38,.91,.086),(0,1.38,.96,.078)], .045))
    # Fine surface modulation is much smaller than the intentional joint overlap.
    add(N, 0, surface(lambda p: trunk(p) + fold(p * A(1,.65,1.6), 19) * .003,
        (-.33,.72,-.55), (.33,1.55,1.06), .010, 1750), hide, "skin")

    # Long, narrow snout with a robust posterior cranium; closed lower jaw is
    # separated by a dark narrow lip groove rather than an exposed row of teeth.
    skull = blend(.025, ball((0,1.38,.86),(.095,.092,.097)),
        ball((0,1.435,1.02),(.113,.103,.162)),
        ball((0,1.405,1.195),(.078,.066,.146)),
        ball((0,1.39,1.30),(.047,.044,.045)))
    skull = carve(.009, skull,
        both(ball((.105,1.455,1.035),(.029,.031,.036))),
        both(ball((.053,1.417,1.276),(.012,.007,.015))))
    jaw = blend(.018, ball((0,1.342,1.025),(.091,.045,.13)),
        ball((0,1.337,1.165),(.063,.030,.138)),
        ball((0,1.355,1.28),(.040,.024,.049)))
    def lip(z):
        return 1.365 - .012 * np.clip((z-1.08)/.24,0,1)
    def head(p):
        g = lip(p[:,2]) - p[:,1]
        return np.maximum(skull(p), np.where(p[:,2]>1.09,g,-9))
    def jaw_soft(p):
        return np.maximum(jaw(p), np.where(p[:,2]>1.09,p[:,1]-lip(p[:,2])+.003,-9))
    add(N, 1, surface(head, (-.15,1.28,.75), (.15,1.56,1.36), .0055, 1150), hide, "skin")
    add(N, 1, surface(jaw_soft, (-.13,1.28,.87), (.13,1.41,1.35), .0055, 460), hide, "skin")
    eye = bmesh.new()
    bmesh.ops.create_uvsphere(eye, u_segments=12, v_segments=8, radius=.020,
        matrix=Matrix.Translation(V((.104,1.455,1.035))) @ rot("y",72))
    def eye_paint(p,n):
        d = A(math.sin(math.radians(72)),0,math.cos(math.radians(72)))
        side = A(-d[2],0,d[0])
        iris = n @ d > .64
        pupil = np.abs(n @ side) < .19
        return np.where(iris[:,None], np.where(pupil[:,None],c3(0x14100B),c3(0xE6AA37)),c3(0x241B10))
    add(N,1,eye,eye_paint,"resin",both_=1,ao=.35)

    # Upper leg is a closed smooth sculpt around the exact legacy hip/knee/ankle.
    # The Rust assembly appends the unmodified original lower-foot triangle records.
    leg = blend(.035, ball((.20,.89,.065),(.128,.190,.153)),
        chain([(.20,.98,0,.120),(.226,.79,.13,.106),(.25,.58,.22,.078),
               (.245,.43,.085,.065),(.23,.20,-.14,.049)],.030))
    add(N,3,surface(lambda p: leg(p)+fold(p*A(1,1.4,1),21)*.0025,
        (.055,.145,-.20),(.37,1.12,.32),.008,850),hide,"skin",both_=2)

    # Both tail shells enclose the exact shared distal pivot at z=-1.25.
    tail0 = chain([(0,1.02,-.36,.181),(0,1.013,-.76,.143),(0,1.0,-1.25,.108)], .026,(.92,1,1))
    tail1 = chain([(0,1.0,-1.25,.107),(0,.98,-1.75,.071),(0,.96,-2.25,.008)], .020,(.92,1,1))
    add(N,4,surface(tail0,(-.22,.79,-1.38),(.22,1.25,-.15),.011,480),hide,"skin")
    add(N,5,surface(tail1,(-.14,.85,-2.28),(.14,1.14,-1.12),.008,440),hide,"skin")

    # Folded three-digit forelimbs; tapered feather vanes on the outer forearm.
    arm = blend(.017, chain([(.1612,1.04,.5168,.048),(.2112,.84,.6168,.033),
          (.2112,.82,.71,.026),(.2112,.80,.7868,.015)],.015),
          *[limb((.2112,.80,.76),(x,.785,.803),.011,.007) for x in (.195,.211,.227)])
    add(N,6,surface(arm,(.10,.75,.46),(.28,1.10,.83),.006,390),hide,"skin",both_=6)
    # Closed curved tapered vanes, individually anchored into the forearm.
    for i in range(5):
        z=.638+i*.022
        a=(.225,.846-i*.006,z)
        b=(.254,.771-i*.003,z-.047)
        add(N,6,spike(a,b,.011,(.007,-.006,-.006),4,2),plain(QUILL),"skin",both_=6,ao=.6)


# ---------------------------------------------------------------------------------------------- Alien of the hives
def alien():
    HI, MID, LOW = np.float32((0.95, 0.95, 0.97)), np.float32((0.62, 0.63, 0.66)), np.float32((0.26, 0.27, 0.29))

    def shell(p, n):
        """Plates: light on their crests, dark in the grooves. The instance gives the color."""
        k = 0.5 + noise3(p, 24, 3) * 0.35 + n[:, 1] * 0.16
        return LOW + (HI - LOW) * np.clip(k, 0, 1)[:, None]

    def plates(p, along, pitch, deep):
        """Rows of overlapping rings along an axis."""
        t = (along / pitch) % 1
        return deep * (t**2 - 0.33)

    # Thorax: a keel, ribs like fingers and the narrow waist of an ant with its knot
    chest = blend(0.05, ball((0, 1.245, 0.020), (0.150, 0.155, 0.122)), both(ball((0.150, 1.325, 0.020), (0.088, 0.062, 0.066))), ball((0, 1.09, 0.012), (0.090, 0.10, 0.078)))
    waist = blend(0.022, chain([(0, 1.04, 0.006, 0.060), (0, 0.930, -0.008, 0.036), (0, 0.84, -0.022, 0.040)], 0.02), ball((0, 0.905, -0.012), (0.056, 0.026, 0.052)))
    pelvis = blend(0.035, ball((0, 0.765, -0.040), (0.112, 0.082, 0.096)), both(ball((0.125, 0.775, -0.020), (0.055, 0.066, 0.066))))
    collar = chain([(0, 1.36, 0.010, 0.074), (0, 1.445, 0.022, 0.060)])

    def torso(p):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        d = blend(0.035, chest, waist, pelvis, collar)(p)
        a = np.arctan2(x, z + 0.02)
        rib = np.cos((y - 0.055 * np.cos(a * 1.6)) * 172)
        d = d - 0.0085 * np.clip(rib, -0.6, 1) * np.exp(-(((y - 1.175) / 0.10) ** 2)) * np.clip((a - 0.16) * 6, 0, 1) * np.clip((2.8 - a) * 3, 0, 1)
        d = np.minimum(d, brick((0, 1.215, 0.128), (0.011, 0.115, 0.022), 0.010, rot("x", -6).to_3x3())(p))
        return d + noise3(p, 46, 2) * 0.0022

    def torso_paint(p, n):
        a = np.arctan2(np.abs(p[:, 0]), p[:, 2] + 0.02)
        rib = np.cos((p[:, 1] - 0.055 * np.cos(a * 1.6)) * 172) * np.exp(-(((p[:, 1] - 1.175) / 0.11) ** 2))
        return shell(p, n) * (0.80 + 0.32 * rib)[:, None]

    N = "XenomorphUnified"
    add(N, 0, mesh(torso, (-0.27, 0.65, -0.18), (0.27, 1.54, 0.18), 0.0078, 2300), torso_paint, "chitin")
    for k in range(6):  # spines of the back, one over the other
        y = 0.99 + k * 0.066
        z = -0.075 - 0.045 * math.sin(k / 5 * 2.6)
        add(N, 0, spike((0, y, z), (0, y + 0.045, z - 0.085 - 0.03 * math.sin(k / 5 * 3)), 0.021, (0, 0.012, 0), 6, 3), shell, "chitin")
    for a, b in (((0.105, 1.335, -0.075), (0.215, 1.60, -0.30)), ((0.058, 1.29, -0.095), (0.105, 1.46, -0.37))):  # breathing tubes, open at the end
        add(N, 0, tube([V(a), V(a).lerp(V(b), 0.35) + V((0.012, 0.045, -0.01)), V(a).lerp(V(b), 0.72) + V((0.01, 0.03, 0)), V(b)], 0.026, 8), lambda p, n: shell(p, n) * (0.55 + 0.45 * np.cos(p[:, 2] * 210))[:, None], "chitin", both_=0)

    # Head: ours. Two lobes as in an ant, a crest that splits in two blades, compound eyes and no dome
    cranium = blend(0.040, ball((0, 1.600, 0.120), (0.100, 0.070, 0.140)), both(ball((0.060, 1.632, -0.020), (0.064, 0.064, 0.115))), chain([(0, 1.590, 0.19, 0.070), (0, 1.553, 0.315, 0.044)], 0.03, (1.22, 0.84, 1)))
    blades = both(blend(0.02, chain([(0.058, 1.668, -0.06, 0.038), (0.082, 1.722, -0.24, 0.024), (0.096, 1.742, -0.44, 0.006)], 0.02, (0.62, 1.25, 1))))
    neck = chain([(0, 1.400, 0.005, 0.052), (0, 1.480, 0.045, 0.044), (0, 1.560, 0.085, 0.056)])

    def head(p):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        d = blend(0.030, cranium, neck)(p)
        d = blend(0.022, lambda _: d, blades)(p)
        d = d + 0.012 * np.exp(-((x / 0.010) ** 2)) * (y > 1.60) * np.clip((0.22 - z) * 8, 0, 1)  # the furrow between the lobes
        d = d + 0.0040 * np.clip(np.cos((z + x * 0.8) * 95), 0, 1) * (y > 1.58) * (z < 0.16) * (x > 0.02)
        d = np.maximum(d, -brick((0, 1.528, 0.33), (0.050, 0.010, 0.055), 0.008)(p))  # the mouth
        return d - np.clip(np.cos(y * 190), 0, 1) * 0.004 * (y < 1.53) * (z < 0.10)

    def head_paint(p, n):
        mouth = brick((0, 1.528, 0.33), (0.050, 0.010, 0.055), 0.008)(p) < 0.004
        furrow = np.exp(-((p[:, 0] / 0.012) ** 2)) * (p[:, 1] > 1.60) * 0.5
        return np.where(mouth[:, None], LOW * 0.5, shell(p, n) * (1.06 - furrow)[:, None])

    add(N, 1, mesh(head, (-0.14, 1.34, -0.47), (0.14, 1.80, 0.40), 0.0066, 2500), head_paint, "chitin")
    eyes = blend(0.004, ball((0.094, 1.612, 0.196), (0.020, 0.030, 0.050)), ball((0.076, 1.585, 0.262), (0.010, 0.012, 0.016)))
    facet = lambda p: 0.0016 * np.cos(p[:, 1] * 620) * np.cos((p[:, 2] + p[:, 1] * 0.5) * 620)
    add(N, 1, mesh(lambda p: eyes(p) - facet(p), (0.05, 1.56, 0.13), (0.13, 1.66, 0.29), 0.0050, 220), lambda p, n: np.ones_like(p) * (0.85 + 0.15 * np.sign(facet(p)))[:, None], "chitin", both_=1, ao=0.4)
    # Feelers with an elbow, and palps under the mouth
    add(N, 1, tube([(0.038, 1.630, 0.285), (0.085, 1.700, 0.335), (0.118, 1.735, 0.365), (0.132, 1.700, 0.470), (0.130, 1.640, 0.570)], 0.0065, 6), shell, "chitin", both_=1)
    for x, l in ((0.014, 0.055), (0.030, 0.042)):
        add(N, 1, spike((x, 1.520, 0.315), (x * 0.7, 1.520 - l, 0.355), 0.0075, (0, 0, 0.012), 5, 3), lambda p, n: np.ones_like(p) * 0.9, "resin", both_=1)
    # Mandibles: sickles with a saw inside, each one on its joint
    sickle = blend(0.012, chain([(0.052, 1.545, 0.285, 0.030), (0.098, 1.535, 0.350, 0.026), (0.104, 1.523, 0.430, 0.019), (0.066, 1.514, 0.505, 0.010), (0.022, 1.510, 0.540, 0.003)], 0.016, (1, 0.72, 1)))
    add(N, 9, mesh(lambda p: sickle(p) + noise3(p, 60, 1) * 0.0015, (0.0, 1.48, 0.24), (0.15, 1.60, 0.56), 0.0052, 420), lambda p, n: shell(p, n) * 1.05, "chitin", both_=8)
    for a, b in (((0.092, 1.522, 0.395), (0.058, 1.519, 0.400)), ((0.090, 1.519, 0.440), (0.055, 1.516, 0.442)), ((0.074, 1.515, 0.480), (0.046, 1.513, 0.476))):
        add(N, 9, spike(a, b, 0.0095, (0, 0, 0.003), 5, 2), lambda p, n: np.ones_like(p), "resin", both_=8)

    # Arms: plates with a blade behind the elbow, four long claws
    SH, EL, WR = (0.300, 1.330, 0.040), (0.365, 1.010, -0.030), (0.340, 0.700, 0.050)
    arm_ = blend(0.018, ball((0.300, 1.325, 0.038), (0.062, 0.070, 0.062)), chain([(*SH, 0.046), (0.335, 1.190, 0.018, 0.052), (*EL, 0.028)], 0.02), chain([(*EL, 0.034), (0.366, 0.90, -0.004, 0.044), (*WR, 0.021)], 0.02), brick((0.336, 0.655, 0.058), (0.012, 0.034, 0.030), 0.010))
    blade = chain([(0.368, 1.00, -0.045, 0.022), (0.384, 1.075, -0.125, 0.013), (0.386, 1.150, -0.165, 0.005)], 0.01, (0.55, 1, 1))
    add(N, 3, mesh(lambda p: blend(0.012, arm_, blade)(p) + plates(p, p[:, 1], 0.047, 0.010) + noise3(p, 50, 2) * 0.002, (0.21, 0.60, -0.20), (0.44, 1.42, 0.14), 0.0070, 820), shell, "chitin", both_=2)
    for f, l in enumerate((0.85, 1.05, 1.0, 0.8)):
        z = -0.030 + f * 0.026
        p0, p1, p2 = V((0.340, 0.632, z + 0.058)), V((0.352, 0.632 - 0.064 * l, z * 1.35 + 0.070)), V((0.318, 0.632 - 0.180 * l, z * 1.6 + 0.112))
        add(N, 3, rod(p0, p1, 0.0115, 6, 0.0100), shell, "chitin", both_=2)
        add(N, 3, spike(p1, p2, 0.0115, (0.012, 0, 0.004), 6, 3), lambda p, n: shell(p, n) * 1.05, "chitin", both_=2)

    # A second pair, small and folded as those of a mantis
    small = blend(0.010, chain([(0.115, 1.120, 0.060, 0.030), (0.215, 1.045, 0.165, 0.019), (0.190, 1.120, 0.300, 0.017)], 0.012), chain([(0.190, 1.120, 0.300, 0.016), (0.150, 1.030, 0.365, 0.009), (0.118, 0.975, 0.355, 0.002)], 0.008))
    add(N, 11, mesh(lambda p: small(p) + plates(p, p[:, 2], 0.03, 0.005), (0.07, 0.95, 0.02), (0.25, 1.17, 0.40), 0.0062, 420), shell, "chitin", both_=10)

    # Legs that end in two hooks, as those of an insect
    HP, KN, AN, TO = (0.160, 0.760, -0.020), (0.205, 0.455, 0.175), (0.200, 0.175, -0.125), (0.194, 0.034, 0.055)
    leg_ = blend(0.020, chain([(*HP, 0.072), (0.190, 0.62, 0.072, 0.074), (*KN, 0.036)], 0.03), ball((0.205, 0.468, 0.190), (0.040, 0.055, 0.034)), chain([(*KN, 0.040), (0.205, 0.345, 0.045, 0.048), (*AN, 0.022)], 0.02), chain([(*AN, 0.027), (*TO, 0.022)], 0.02))
    spur = chain([(0.200, 0.185, -0.130, 0.020), (0.202, 0.250, -0.215, 0.011), (0.203, 0.330, -0.262, 0.005)], 0.01, (0.6, 1, 1))
    add(N, 5, mesh(lambda p: np.maximum(blend(0.012, leg_, spur)(p) + plates(p, -p[:, 1], 0.052, 0.011) + noise3(p, 50, 2) * 0.002, 0.004 - p[:, 1]), (0.05, -0.01, -0.29), (0.31, 0.87, 0.26), 0.0080, 880), shell, "chitin", both_=4)
    for dx, l in ((-0.052, 0.155), (0.052, 0.155), (0.0, 0.175)):
        add(N, 5, spike((TO[0] + dx * 0.25, 0.034, 0.055), (TO[0] + dx * 1.4, 0.004, 0.055 + l), 0.021, (0, 0.022, 0), 6, 4), shell, "chitin", both_=4)

    # Abdomen in rings, that grows thin until the sting
    def abdomen(z0, z1, line_, thick, pitch):
        def f(p):
            t = np.clip((-p[:, 2] - z0) / (z1 - z0), 0, 1)
            r = np.interp(t, *thick)
            q = np.hypot(p[:, 0] * 1.08, p[:, 1] - np.interp(t, *line_))
            ring = ((-p[:, 2]) / pitch) % 1
            d = (q - r * (1.10 - 0.30 * ring)) * 0.75
            return np.maximum(d, np.maximum(-p[:, 2] - z1, z0 + p[:, 2]))

        return f

    first = abdomen(0.06, 1.18, ((0, 0.10, 0.35, 0.7, 1), (0.775, 0.785, 0.795, 0.83, 0.862)), ((0, 0.06, 0.14, 0.34, 0.62, 1), (0.055, 0.050, 0.085, 0.112, 0.082, 0.050)), 0.100)
    first_ = lambda p: np.minimum(first(p), ball((0, 0.78, -0.18), 0.062)(p))
    second = abdomen(1.10, 2.10, ((0, 0.5, 1), (0.858, 0.955, 1.080)), ((0, 0.12, 0.5, 1), (0.036, 0.046, 0.034, 0.015)), 0.078)
    ringed = lambda pitch: (lambda p, n: shell(p, n) * (1.10 - 0.55 * (((-p[:, 2]) / pitch) % 1))[:, None])
    add(N, 6, mesh(first_, (-0.15, 0.62, -1.20), (0.15, 0.98, -0.04), 0.0095, 850), ringed(0.100), "chitin")
    add(N, 7, mesh(second, (-0.07, 0.78, -2.12), (0.07, 1.13, -1.08), 0.0075, 620), ringed(0.078), "chitin")
    sting = blend(0.01, ball((0, 1.085, -2.130), (0.032, 0.034, 0.058)), chain([(0, 1.092, -2.16, 0.020), (0, 1.165, -2.29, 0.011), (0, 1.165, -2.41, 0.0015)], 0.012))
    add(N, 7, mesh(sting, (-0.05, 1.03, -2.42), (0.05, 1.20, -2.05), 0.0062, 260), shell, "chitin")
    for k in range(5):
        z = -0.30 - k * 0.165
        r = float(np.interp((-z - 0.06) / 1.12, (0, 0.06, 0.14, 0.34, 0.62, 1), (0.055, 0.050, 0.085, 0.112, 0.082, 0.050)))
        y = float(np.interp((-z - 0.06) / 1.12, (0, 0.10, 0.35, 0.7, 1), (0.775, 0.785, 0.795, 0.83, 0.862)))
        add(N, 6, spike((0, y + r * 0.8, z), (0, y + r * 0.8 + 0.055, z - 0.075), 0.014, (0, 0.010, 0), 5, 2), shell, "chitin")


for name, build in (("rex", rex), ("alien", alien), ("raptor", raptor)):
    if not only or name in only:
        pieces.clear()
        build()
        far = [p.copy() for p in pieces]
        write(out / f"{name}.glb", pieces, reach=0.16 if name == "rex" else 0.10, dark=0.30)
        if name == "alien":
            # The same alien, seen from far away
            for p in far:
                p.node = p.node.replace("Unified", "Lod")
                bmesh.ops.triangulate(p.bm, faces=p.bm.faces)
                tree, near = p.paint, BVHTree.FromBMesh(p.bm)
                corners_ = [v.co.copy() for v in p.bm.verts]
                index = [[v.index for v in f.verts] for f in p.bm.faces]
                p.paint = lambda q, _, tree=tree, near=near, c=corners_, i=index: tree(min((c[k] for k in i[near.find_nearest(q)[2]]), key=lambda v: (v - q).length), None)
                p.bm = modify(p.bm, "DECIMATE", ratio=0.095 if len(p.bm.faces) > 150 else 0.30)
            write(out / "alien_far.glb", far, reach=0.10, dark=0.30)
