"""What the two people share: the bones of the game, the face, hands, boots and pouches.

Garments are cloth that falls on a body; the face comes from the CC0 heads of `../blender-lab/anatomy`."""

import numpy as np

from studio import *

UPPER_ARM, FOREARM, THIGH, SHIN, BOOT = 0.29, 0.26, 0.42, 0.41, 0.09
HIP = THIGH + SHIN + BOOT
SHOULDER, NECK = (0.21037, 0.53293, -0.02539), (0.0, 0.65876, -0.00202)  # those of marine.chr
ELBOW, WRIST = SHOULDER[0] + UPPER_ARM, SHOULDER[0] + UPPER_ARM + FOREARM
Y, Z = HIP + SHOULDER[1], SHOULDER[2]
EYES = (0.0, HIP + NECK[1] + 0.1370, NECK[2] + 0.0745)
LEG = mul(shift(0, HIP, 0), rot("y", math.degrees(0.10)), shift(0.098, 0, 0), rot("z", math.degrees(0.045)))
LOWER = mul(LEG, shift(0, -THIGH, 0))
HEAD = shift(0, HIP + NECK[1], NECK[2])
HAND = frame((WRIST, Y, Z), (0, 0, 1), (-1, 0, 0), (0, -1, 0))
AX = "ax = abs(x);"
GRAIN = "1 + noise(420, 1)*0.06 + noise(9, 2)*0.09"


def inside(m, names="qx qy qz", x="abs(x)"):
    """Formulas of a point in the axes of `m`, for looks and pins."""
    r = np.linalg.inv(np.array(m, float))
    return " ".join(f"{n} = {r[i][0]:.6f}*{x} + ({r[i][1]:.6f})*y + ({r[i][2]:.6f})*z + ({r[i][3]:.6f});" for i, n in enumerate(names.split()))


# --- To find places on a shape: the same distances, here in Python
def dist(s, p):
    op = s["op"]
    if op == "ball":
        r = np.broadcast_to(np.array(s["r"], float), 3)
        q = (p - np.array(s["at"])) / r
        k = np.linalg.norm(q)
        return k * (k - 1) / max(np.linalg.norm(q / r), 1e-6)
    if op == "limb":
        a, b = np.array(s["a"]), np.array(s["b"])
        k = np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
        return np.linalg.norm(p - a - k * (b - a)) - (s["ra"] + (s["rb"] - s["ra"]) * k)
    if op == "brick":
        q = np.abs(p - np.array(s["at"])) - np.array(s["half"]) + s["round"]
        return np.linalg.norm(np.maximum(q, 0)) + min(q.max(), 0) - s["round"]
    if op == "both":
        return dist(s["of"], np.array([abs(p[0]), p[1], p[2]]))
    if op == "grow":
        return dist(s["of"], p) - s["by"]
    if op == "join":
        d = None
        for t in s["of"]:
            e = dist(t, p)
            d = e if d is None else min(d, e) - (max(s["k"] - abs(d - e), 0) ** 2 / (4 * s["k"]) if s["k"] else 0)
        return d
    raise ValueError(op)


def stick(shape, x=0.0, y=0.0, back=False, side=False, toward=None, turn=0.0, out=0.018, lean=0.35):
    """Axes of something stuck to a shape: +Z looks outside. `toward` are degrees around it, from the front to the left."""
    if toward is not None:
        a = math.radians(toward)
        d = np.array([-math.sin(a), 0, -math.cos(a)])
        o = np.array([x, y, 0.0]) - d * 0.6
    elif side:
        o, d = np.array([0.6 * (1 if x > 0 else -1), y, 0.0]), np.array([-1.0 if x > 0 else 1.0, 0, 0])
    else:
        o, d = np.array([x, y, -0.6 if back else 0.6]), np.array([0, 0, 1.0 if back else -1.0])
    for _ in range(80):
        o = o + d * dist(shape, o) * 0.8
    e = 1e-3
    n = np.array([dist(shape, o + np.eye(3)[i] * e) - dist(shape, o - np.eye(3)[i] * e) for i in range(3)])
    n = unit((n[0], n[1] * lean, n[2]))
    right = unit(cross((0, 1, 0), n))
    return mul(frame(tuple(o + np.array(n) * out), right, cross(n, right), n), rot("z", turn))


# --- Paint
def dust(k=1.0, color="#A8936E"):
    return layer(color, f"clamp((clamp((0.55 - y)/0.5, 0, 1)*0.35 + clamp(noise(5, 2), 0, 1)*0.12)*{k}, 0, 0.7)")


CAMO = """big = max(abs(nx), max(abs(ny), abs(nz)))*0.9999;
cx = if(abs(nx) > big, floor(x/0.05)*0.05, floor(x/0.0046)*0.0046);
cy = if(abs(ny) > big, floor(y/0.05)*0.05, floor(y/0.0046)*0.0046)*1.5;
cz = if(abs(nz) > big, floor(z/0.05)*0.05, floor(z/0.0046)*0.0046);
c4 = noise_at(cx + 71.9, cy, cz, 52, 2); c1 = noise_at(cx + 3.1, cy, cz, 15, 2) + c4*0.38; c2 = noise_at(cx + 17.7, cy, cz, 19, 2) + c4*0.42; c3 = noise_at(cx + 41.3, cy, cz, 25, 2) + c4*0.5;"""
WOODLAND = [layer("#6F6A4C", "c1 > 0.24"), layer("#4C3D2C", "c2 > 0.20"), layer("#1E1E19", "c3 > 0.36")]
GREEN = "#3F4632"


def plain(m, color, rough=0.85, grain=1.0, dirt=0.0, extra=()):
    name = f"p{color[1:]}{int(rough * 100)}{int(grain * 10)}{int(dirt * 10)}"
    return m.look(name, color, layer(tone=f"1 + noise(420, 1)*{0.06 * grain:.3f} + noise(9, 2)*0.09"), *extra, *([dust(dirt)] if dirt else []), rough=rough)


WEAVE = "noise(520, 1)*0.00016"


# --- Hands
def hand(curl=(24, 46, 34), spread=3, thumb=(30, 38, 20), fan=3.0):
    """Left hand from the wrist: fingers to -Y, the palm looks to +Z. `curl` are the degrees of each joint."""
    V = lambda *p: np.array(p, float)
    palm = join(brick((0, -0.052, 0), (0.040, 0.044, 0.0135), 0.0125), limb((0, 0.03, 0), (0, -0.02, 0), 0.0255, 0.026, (1.12, 1, 0.8)), ball((-0.022, -0.038, 0.011), (0.017, 0.028, 0.013)), ball((0.024, -0.045, 0.009), (0.013, 0.032, 0.010)), k=0.02)
    fingers = []
    for i, (ls, r) in enumerate(zip(((0.044, 0.026, 0.021), (0.048, 0.030, 0.022), (0.045, 0.028, 0.022), (0.036, 0.021, 0.019)), (0.0098, 0.0100, 0.0095, 0.0083))):
        x = -0.031 + i * 0.0205
        at_, turn, side = V(x, -0.092 + 0.004 * abs(i - 1.2), -0.002), 0.0, math.radians((i - 1.4) * spread)
        joints = [V(x * 0.9, -0.055, -0.002), at_]
        for k, l in enumerate(ls):
            turn += math.radians(curl[k] + fan * i)
            at_ = at_ + V(math.sin(side) * math.cos(turn), -math.cos(side) * math.cos(turn), math.sin(turn)) * l
            joints.append(at_)
        fingers.append(join(*[limb(joints[k], joints[k + 1], r * a, r * b) for k, (a, b) in enumerate(((1.0, 1.08), (1.08, 0.98), (0.98, 0.93), (0.93, 0.80)))], k=0.004))
    a, b, c = (math.radians(t) for t in thumb)
    p = [V(-0.024, -0.020, 0.006)]
    for w, up, l in ((1.1, b, 0.046), (0.55, b + c, 0.034), (0.15, b + 1.6 * c, 0.026)):
        d = V(-math.sin(a) * w, -math.cos(a), math.sin(up))
        p.append(p[-1] + d / np.linalg.norm(d) * l)
    digit = join(limb(p[0], p[1], 0.0155, 0.0125), limb(p[1], p[2], 0.0120, 0.0110), limb(p[2], p[3], 0.0112, 0.0088), k=0.006)
    whole = join(join(palm, digit, k=0.010), *fingers, k=0.004)
    return {"op": "place", "of": whole, "matrix": flat([[-1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]])}


# --- The face
def head(m, name, tone, lips, brow, crop, iris, shape=None, stubble=0.0, faces=4300, thick=0.0056):
    """Skin and eyes. `shape(v)` changes the anatomy a little, so that nobody has the same face."""
    d = np.load(ROOT / "tools" / "blender-lab" / "anatomy" / "male_head.npz")
    v, t, eyes = d["v"].astype(float), d["t"], d["eyes"].astype(float)
    keep = (v[:, 1] > -0.130) | (np.hypot(v[:, 0], v[:, 2] + 0.078) < 0.058 + np.clip(v[:, 1] + 0.150, 0, 1) * 0.35)
    t = t[keep[t].all(1)]
    if shape is not None:
        v = shape(v)
    file = f"head_{name}.obj"
    folder = ROOT / "target" / "studio-models"
    folder.mkdir(parents=True, exist_ok=True)
    text = "".join("v %.6f %.6f %.6f\n" % tuple(p) for p in v) + "".join("f %d %d %d\n" % tuple(f + 1) for f in t)
    if not (folder / file).exists() or (folder / file).read_text() != text:
        (folder / file).write_text(text)
    spot = lambda a, b, c, r: f"exp(0 - ((hx - {a})/{r[0]})^2 - ((hy - ({b}))/{r[1]})^2)*(hz > {c})"
    lets = f"""hx = abs(x); hy = y - {EYES[1]:.5f}; hz = z - {EYES[2]:.5f}; sx = sign(x);
half = 0.0265; k = clamp(1 - (hx/half)^2, 0, 1);
bow = 0.0056*k^0.75*(1 - 0.22*exp(0 - (hx/0.0035)^2));
mouth = clamp(min((bow - (hy + 0.0715))/0.0011, (hy + 0.0715 + 0.0088*k^0.6)/0.0016), 0, 1)*(hz > 0 - 0.02)*(hx < half);
b = clamp((hx - 0.012)/0.041, 0, 1);
arch = 0.0180 + 0.0028*sin(clamp(b*1.25, 0, 1)*2.5) - 0.0035*b^3;
wide = {thick}*(1 - b*0.62)*clamp(b*9, 0.35, 1);
hairs = noise_at(x*0.8 + sx*hy*0.9, hy*0.45 - hx*0.35, 0, 900, 1);
arc = clamp((wide - abs(hy - arch))/0.0013, 0, 1)*(hx > 0.011)*(hx < 0.054)*(hz > 0 - 0.03);
er = hypot(hypot(hx - 0.03288, hy), hz);
jaw = clamp(step(0.046, 0.070, 0 - hy)*step(0 - 0.075, 0 - 0.040, hz)*if(hy > 0 - 0.108, 1, step(0 - 0.150, 0 - 0.112, hy)) + {spot(0, -0.055, 0, (0.024, 0.006))}, 0, 1)*(1 - {spot(0.022, -0.050, 0, (0.010, 0.008))});"""
    layers = [
        layer(tone="1 + noise(34, 3)*0.07 + noise(240, 2)*0.05"),
        layer(mask=f"clamp({spot(0.046, -0.034, -0.05, (0.020, 0.020))}*0.55 + {spot(0, -0.034, 0, (0.014, 0.014))}*0.75 + (hx > 0.076)*(hz < 0 - 0.05)*0.7 + {spot(0.034, 0, -0.02, (0.022, 0.012))}*0.35, 0, 1)", tint=[0.97, 0.78, 0.76]),
        layer(mask=spot(0.030, -0.012, -0.02, (0.017, 0.006)), tint=[0.90, 0.85, 0.90]),
        layer(tone="1.07", mask=spot(0, 0.052, 0, (0.035, 0.022)), rough=0.60),
        layer(mask="clamp(noise(420, 1) - 0.42, 0, 1)*(hz > 0 - 0.03)", tint=[0.65, 0.45, 0.35]),
    ]
    if stubble:
        layers.append(layer(mask=f"clamp(jaw*(0.70 + 0.60*noise(900, 1))*{stubble}, 0, 1)", tint=[0.36, 0.42, 0.50]))
    layers += [
        layer(lips, "mouth*0.85", rough=0.40),
        layer(tone="0.35", mask="line(hy + 0.0715 + 0.0012*(hx/half)^2, 0.0009)*(hx < half*1.02)*(hz > 0 - 0.02)"),
        layer(brow, "clamp(arc*(0.95 + hairs*0.12), 0, 0.92)"),
        layer(tone="if(hy > 0 - 0.002, 0.20, 0.62)", mask="clamp((0.01355 - er)/0.0006, 0, 1)*(hz > 0 - 0.012)"),
        layer(crop, "(((hz < 0 - 0.062 + clamp(hy - 0.02, 0, 0.1)*0.5) & (hy > 0 - 0.030 - clamp(0 - hz - 0.1, 0, 0.07)*0.5) & ((hx < 0.0775) | (hy > 0.016))) | (hy > 0.066 - hx*0.25))*(noise(800, 1) > 0 - 0.9)*0.92", rough=0.8),
    ]
    m.look("face", tone, *layers, rough=0.66, lets=lets)
    skull = {"op": "mesh", "file": file, "at": list(EYES)}
    m.add({"from": "mesh", "file": file, "at": list(EYES)}, "face", faces=faces, error=0.02, rig="neck", dense=2.0,
        relief="lp = (abs(x) < 0.026)*(abs(y - %.5f) < 0.010)*(z > %.5f); noise(620, 2)*0.00010*(1 - lp) + lp*noise_at(x*5, y, z, 190, 1)*0.00014" % (EYES[1] - 0.070, EYES[2] - 0.02))
    m.look("eye", "#AFA59C",
        layer("#A2705F", "clamp(r - 0.006, 0, 0.006)*70"),
        layer(iris, "r < 0.0060"), layer(tone="(1.05 + noise_at(cos(a)*9, sin(a)*9, r*90, 1.6, 2)*0.55)*clamp((0.0064 - r)/0.0016, 0.25, 1)", mask="r < 0.0060"),
        layer("#030303", "r < 0.0023"), layer(tone="clamp(1 - (ly - 0.0015)*95, 0.45, 1)"), layer("#F0F0F0", "hypot(lx - 0.0020, ly - 0.0026) < 0.0011"),
        rough=0.10, lets="r = if(lz > 0, hypot(lx, ly), 1); a = atan2(ly, lx);")
    for e in eyes:
        m.solid(meet(ball((0, 0, 0), 0.01195), f("0.001 - z")), "eye", 0.0016, shift(*(e + np.array(EYES))), faces=130, error=0.02, reach=0.05, rig="head", dense=3.2, ao=0.25, smooth=80)
    return skull


# --- Boots
def boots(m, leather, sole, tread, lace, dirt=0.5, rough=0.88):
    """Laced, in the axes of the shin; the ground is at y = -0.5."""
    G = -SHIN - BOOT
    upper = join(limb((0, -0.27, -0.022), (0, -0.44, -0.020), 0.055, 0.049), limb((0, G + 0.060, -0.040), (0, G + 0.055, 0.02), 0.043, 0.044), limb((0, G + 0.075, 0.01), (0.002, G + 0.046, 0.115), 0.040, 0.035, (1.06, 1, 1)), ball((0.002, G + 0.046, 0.122), (0.044, 0.034, 0.040)), k=0.05)
    side = [(0.0, -0.094), (0.028, -0.088), (0.045, -0.064), (0.0465, -0.02), (0.0455, 0.02), (0.0500, 0.07), (0.0510, 0.10), (0.0455, 0.135), (0.028, 0.160), (0.0, 0.168)]
    outline = side + [(-x, z) for x, z in side[-2:0:-1]]
    under = carve(slab(soft(outline, 0.03), "top", G, G + 0.026, 0.003), brick((0, G, -0.002), (0.1, 0.008, 0.024), 0.002))
    boot = join(meet(upper, f("%.4f - y" % (G + 0.012))), under, k=0.003)
    m.look("boot", leather,
        layer(tone="(1 + noise(420, 1)*0.08 + noise(9, 2)*0.09)*(1 - clamp(noise_at(lx, ly, lz, 26, 2), 0, 1)*0.35)"),
        layer(tone="0.72", mask="front*(abs(lx) < 0.018)"),
        layer(tone="0.55", mask="max(line(lz - 0.066 - abs(lx)*0.25, 0.0011), line(up - 0.128 - lz*0.35, 0.0011)*(lz < 0))*(up > 0.026)"),
        layer(lace, "front*(abs(lx) < 0.024)*((every(up + abs(lx)*0.55, 0.0165) < 0.0026) | (abs(abs(lx) - 0.022) < 0.0028))"),
        layer(sole, "up < 0.0255", rough=0.75), layer(tread, "up < 0.0125"), dust(dirt), rough=rough,
        lets=f"up = ly - ({G}); front = (lz > 0 - 0.005)*(up > 0.075)*(up < 0.205)*((lz < 0.075) | (up > 0.09));")
    m.solid(boot, "boot", 0.0042, LOWER, mirror=True, faces=950, error=0.02, reach=0.7, rig="shin",
        relief=f"up = ly - ({G}); front = (lz > 0 - 0.005)*(up > 0.075)*(up < 0.205)*((lz < 0.075) | (up > 0.09)); front*(abs(lx) < 0.024)*(every(up + abs(lx)*0.55, 0.0165) < 0.0026)*0.0018 - (up < 0.0125)*(every(lz, 0.016) < 0.0035)*0.003 + noise_at(lx, ly, lz, 190, 1)*0.00025 - line(lz - 0.066 - abs(lx)*0.25, 0.0011)*0.0008")


# --- What hangs from the clothes
def pouch(m, size_, here, base, extra=(), lets="", flap=0.42, tape=None, rig="body", rough=0.88, clip="#26241F", **kw):
    """A cloth box with a flap, a seam around it and a strap with its buckle."""
    w, h, d = size_
    shape = join(relief(brick((0, 0, d / 2), (w / 2, h / 2, d / 2), 0.011), f"0.0035*cos(x/{w}*3)*cos(y/{h}*3) + noise(24, 2)*0.0016"), brick((0, h / 2 - h * flap / 2 + 0.003, d / 2 + 0.002), (w / 2 + 0.0025, h * flap / 2, d / 2 + 0.0035), 0.009))
    fold, buckle = h / 2 - h * flap + 0.003, h / 2 - h * flap - 0.004
    edges = f"e = min({w / 2} - abs(lx), {h / 2} - abs(ly)); tp = (abs(lx) < 0.0125)*(lz > {d * 0.55:.4f}); bk = tp*(abs(ly - ({buckle:.4f})) < 0.012);"
    layers = [*extra, layer(tone=GRAIN), layer(tone=f"1 - 0.35*line(e - 0.006, 0.0009)*(fract((lx + ly)/0.0045) < 0.62) - 0.4*line(ly - ({fold:.4f}), 0.0020)")]
    if tape:
        layers += [layer(tape, "tp"), layer(clip, "bk", rough=0.5)]
    name = f"pouch{len(m.doc['looks'])}"
    m.look(name, base, *layers, rough=rough, lets=lets + edges)
    m.solid(shape, name, 0.0052, here, faces=kw.pop("faces", 160 if w * h > 0.012 else 110), error=0.02, reach=0.4, rig=rig,
        relief=f"{edges} {WEAVE} - line(e - 0.006, 0.0014)*0.0009" + (" + tp*0.0014 + bk*0.0025" if tape else ""), **kw)


def strip(points, wide):
    """A flat band along points, as an outline."""
    left, right = [], []
    for i, p in enumerate(points):
        a, b = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
        d = unit((b[0] - a[0], b[1] - a[1], 0))
        left.append((p[0] - d[1] * wide / 2, p[1] + d[0] * wide / 2))
        right.append((p[0] + d[1] * wide / 2, p[1] - d[0] * wide / 2))
    return left + right[::-1]


def cloth(m, garment, body, look, faces, rig, pin, open_, slack, steps=240, bend=0.10, out=0.012, cell=0.010, relief_=WEAVE, lets=""):
    m.add({"from": "cloth", "cloth": garment, "body": body, "pin": lets + pin, "open": lets + open_, "slack": [lets + s for s in slack], "cell": cell, "steps": steps, "bend": bend, "out": out}, look, faces=faces, error=0.02, rig=rig, layer=0, relief=relief_, smooth=60)
