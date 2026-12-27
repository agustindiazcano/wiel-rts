"""Turns captured motion into the `.clip` files of the game (see skeleton.py), and measures each one.

    python tools/motion/convert.py SOURCES [NAME..] [--blender PATH]

SOURCES is a folder outside of the repository with `100style/*.bvh` and `Frame_Cuts.csv` (Zenodo 8127870,
CC BY 4.0) and `rocketbox/*.max.fbx` (Microsoft-Rocketbox, MIT). The originals are never committed:
only the clips and assets/motion/LICENSE.md.

What it does with each one:
1. Joints in the world at 60 frames per second, without tremor (Butterworth, forward and backward).
2. Contacts: when the lowest end of a sole is close to the ground and still.
3. The cycle that is straightest and closes best, from one contact of the right foot to the next one.
4. The measurements of our skeleton. A foot that is down is nailed to where it stepped, and on the air it
   goes from one of those places to the other; the knees are worked out again.
5. The meter (check.py). A clip that fails is not written.
"""

import argparse
import csv
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check
import legs
import skeleton as sk

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "assets" / "motion"
FPS = 60
UP = np.array([0.0, 1, 0])

# name: (source, frees the hands, options). `way`: which way it goes, in degrees from the front to the left.
# `pace`: speed of the game to which its steps are taken, in m/s. `bend`: how much shorter than straight
# a leg on the ground is kept, in meters. `cut`: Hz of the filter.
# The runs of 100STYLE are trots of 1.6 m/s, too slow for the 3.55 of the game: everybody runs with those of Rocketbox.
CLIPS = {
    "swat_idle": ("Swat_ID", False, {}),
    "swat_walk": ("Swat_FW", False, {"way": 0, "pace": 1.5, "cut": 5.0, "bend": 0.025}),
    "swat_back": ("Swat_BW", False, {"way": 180}),
    "swat_left": ("Swat_SW", False, {"way": 90}),
    "swat_right": ("Swat_SW", False, {"way": -90, "mirror": True}),
    "crouch_idle": ("Crouched_ID", False, {}),
    "crouch_walk": ("Crouched_FW", False, {"way": 0}),
    "crouch_back": ("Crouched_BW", False, {"way": 180}),
    "zombie_walk": ("Zombie_FW", True, {"way": 0}),
    "man_idle": ("m_idle_neutral_01", True, {}),
    "man_walk": ("m_walk_neutral_01", True, {"way": 0, "pace": 1.6, "bend": 0.025}),
    "man_run": ("m_run_neutral_01", True, {"way": 0, "pace": 3.55, "cut": 5.0, "bend": 0.025}),
    "woman_walk": ("f_walk_neutral_01", True, {"way": 0, "pace": 1.4, "bend": 0.025}),
    "woman_run": ("f_run_neutral_01", True, {"way": 0}),
    "hurt_walk": ("m_walk_bruised", True, {"way": 0}),
    "hurt_run": ("m_run_injured", True, {"way": 0, "cut": 6.0}),
}


# --- Sources: dictionaries of joints in meters, Y up ---

STYLE = {"pelvis": "Hips", "neck": "Neck", "head": "Head"}
for _s, _n in (("l", "Left"), ("r", "Right")):
    STYLE |= {f"hip_{_s}": f"{_n}Hip", f"knee_{_s}": f"{_n}Knee", f"ankle_{_s}": f"{_n}Ankle", f"ball_{_s}": f"{_n}Toe"}
    STYLE |= {f"shoulder_{_s}": f"{_n}Shoulder", f"elbow_{_s}": f"{_n}Elbow", f"wrist_{_s}": f"{_n}Wrist"}


def read_bvh(path, first, last):
    names, parents, offsets, stack = [], [], [], []
    with open(path) as f:
        for line in f:
            w = line.split()
            if not w:
                continue
            if w[0] in ("ROOT", "JOINT", "End"):
                names.append("" if w[0] == "End" else w[1])
                parents.append(stack[-1] if stack else -1)
            elif w[0] == "{":
                stack.append(len(names) - 1)
            elif w[0] == "}":
                stack.pop()
            elif w[0] == "OFFSET":
                offsets.append([float(v) for v in w[1:4]])
            elif w[0] == "Frame":
                fps = 1 / float(w[2])
                break
        rows = np.array([np.fromstring(line, sep=" ") for k, line in enumerate(f) if first <= k < last])
    turn, at, c = {}, {}, 3
    for k, name in enumerate(names):
        if not name:
            continue
        y, x, z = np.radians(rows[:, c : c + 3]).T
        c += 3
        q = sk.qmul(sk.qmul(sk.qaxis([0, 1, 0], y), sk.qaxis([1, 0, 0], x)), sk.qaxis([0, 0, 1], z))
        up = parents[k]
        turn[k] = q if up < 0 else sk.qmul(turn[up], q)
        at[k] = rows[:, :3] if up < 0 else at[up] + sk.qrot(turn[up], offsets[k])
    out = {n: at[names.index(b)] / 100 for n, b in STYLE.items()}
    return out | {"turn_head": turn[names.index("Head")]}, fps


def read_fbx(path, blender):
    """One cycle, repeated so that it can be cut anywhere."""
    npz = path.with_suffix(".npz")
    if not npz.exists():
        subprocess.run([blender, "--background", "--factory-startup", "--python", str(HERE / "fbx_joints.py"), "--", str(path), str(npz)], check=True, capture_output=True)
    d = np.load(npz)
    j = {n: d[n] for n in STYLE}
    q = sk.smooth_signs(sk.qmat(d["turn_head"]))
    move = (j["pelvis"][-1] - j["pelvis"][0]) * [1, 0, 1]
    if np.linalg.norm(move) > 0.3:
        n = len(q) - 1
        j = {k: np.concatenate([v[:-1] + move * i for i in range(5)]) for k, v in j.items()}
        q = np.concatenate([q[:-1]] * 5)
        assert len(q) == 5 * n
    # Nobody says which way a head looks at rest: on average, ahead
    mean = np.linalg.eigh(q.T @ q)[1][:, -1]
    return j | {"turn_head": sk.smooth_signs(sk.qmul(q, sk.qconj(mean)))}, float(d["fps"])


# --- Signals ---

def low_pass(x, cut):
    """Butterworth of second order, forward and backward."""
    k = np.tan(np.pi * cut / FPS)
    a0 = 1 + np.sqrt(2) * k + k * k
    b, a1, a2 = k * k / a0, 2 * (k * k - 1) / a0, (1 - np.sqrt(2) * k + k * k) / a0
    pad = min(len(x) - 1, 30)
    x = np.concatenate([2 * x[:1] - x[pad:0:-1], x, 2 * x[-1:] - x[-2 : -pad - 2 : -1]])
    for _ in range(2):
        y = np.empty_like(x)
        x1 = x2 = y1 = y2 = x[0]
        for i in range(len(x)):
            y[i] = b * (x[i] + 2 * x1 + x2) - a1 * y1 - a2 * y2
            x1, x2, y1, y2 = x[i], x1, y[i], y1
        x = y[::-1]
    return x[pad:-pad]


def resample(x, fps, count=None, start=0.0, end=None):
    """Values at 60 per second, or `count` of them from `start` to `end` (in samples of x)."""
    end = len(x) - 1 if end is None else end
    count = count or int((end - start) / fps * FPS) + 1
    at = np.linspace(start, end, count)
    i = np.clip(at.astype(int), 0, len(x) - 2)
    k = (at - i).reshape((-1,) + (1,) * (x.ndim - 1))
    return x[i] * (1 - k) + x[i + 1] * k


def flat(v):
    return v * [1, 0, 1]


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def yaw_of(v):
    return np.arctan2(v[..., 0], v[..., 2])


def ease(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


class Take:
    """The motion, already with the size of our skeleton."""

    def __init__(self, joints, fps, cut=9.0):
        j = {}
        for n, v in joints.items():
            v = resample(np.asarray(v, float), fps)
            j[n] = low_pass(v, cut) if n != "turn_head" else unit(low_pass(sk.smooth_signs(v), 6.0))
        self.n = len(j["pelvis"])
        ground = np.percentile(np.minimum(j["ball_l"][:, 1], j["ball_r"][:, 1]), 5)
        bone = lambda a, b: np.median(np.linalg.norm(j[a] - j[b], axis=1))
        ankle = np.percentile(np.minimum(j["ankle_l"][:, 1], j["ankle_r"][:, 1]), 10) - ground
        self.scale = (sk.THIGH + sk.SHIN + sk.BOOT) / (bone("hip_l", "knee_l") + bone("knee_l", "ankle_l") + ankle)
        for n in j:
            if n != "turn_head":
                j[n] = (j[n] - UP * ground) * self.scale
        self.j = j
        self.hips = (j["hip_l"] + j["hip_r"]) / 2
        self.side = unit(j["hip_l"] - j["hip_r"])
        self.face = unit(np.cross(self.side, UP))
        # Feet: how much each toe points down against its usual place on the ground, and its heading
        self.feet = []
        for s in "lr":
            a, b = j[f"ankle_{s}"], j[f"ball_{s}"]
            d = b - a
            still = np.linalg.norm(np.gradient(b, axis=0), axis=1) * FPS
            low = b[:, 1] < np.percentile(b[:, 1], 25)
            low &= still < np.percentile(still[low], 40)
            # The heading comes from the body: that of a toe that points down says nothing
            body = np.unwrap(yaw_of(self.face))
            out = np.median((yaw_of(d) - body + np.pi)[low] % (2 * np.pi)) - np.pi
            yaw = body + out
            pitch = np.arctan2(-d[:, 1], (d * np.stack([np.sin(yaw), 0 * yaw, np.cos(yaw)], -1)).sum(-1))
            pitch = pitch - np.median(pitch[low])
            real = yaw + (yaw_of(d) - yaw + np.pi) % (2 * np.pi) - np.pi
            face = np.stack([np.sin(yaw), 0 * yaw, np.cos(yaw)], -1)
            toe = face * np.cos(pitch)[:, None] - UP * np.sin(pitch)[:, None]
            up = unit(np.cross(toe, np.cross(UP, face)))
            middle = a - up * sk.BOOT
            self.feet.append({"pitch": pitch, "yaw": yaw, "real": real, "middle": middle, "ends": np.stack([middle + toe * sk.HEEL, middle + toe * sk.TOE], 1)})
        for f in self.feet:
            ends = f["ends"]
            floor = np.percentile(ends[..., 1].min(1), 8)
            f["middle"] = f["middle"] - UP * floor
            f["ends"] = ends = ends - UP * floor
            speed = np.linalg.norm(np.gradient(ends, axis=0)[..., [0, 2]], axis=-1) * FPS
            f["high"], f["speed"] = ends[..., 1].min(1), np.where(ends[..., 1] < ends[..., 1].min(1, keepdims=True) + 0.02, speed, 9).min(1)
        self.moves = np.linalg.norm(flat(np.gradient(self.hips, axis=0)), axis=1).mean() * FPS
        self.contacts = [self.find(f) for f in self.feet]

    def find(self, f):
        """Stretches (first frame, last frame + 1) in which a foot holds the ground."""
        down = (f["high"] < 0.045) & (f["speed"] < 0.30 + 0.16 * self.moves)
        spans = [list(r) for r in check.runs(down)]
        joined = []
        for a, b in spans:
            if joined and a - joined[-1][1] <= 4:
                joined[-1][1] = b
            else:
                joined.append([a, b])
        joined = [r for r in joined if r[1] - r[0] >= 6]
        # It goes on until the foot really leaves
        near = (f["high"] < 0.030) & (f["speed"] < 0.45 + 0.30 * self.moves)
        for r in joined:
            while r[0] > 0 and near[r[0] - 1]:
                r[0] -= 1
            while r[1] < self.n and near[r[1]]:
                r[1] += 1
        return [(a, b) for (a, b), (c, _) in zip(joined, joined[1:] + [[9**9, 0]]) if b < c]


# --- Cutting ---

def cycles(take, way):
    """Candidates: (cost, start, end) between contacts of the right foot, with one of the left halfway."""
    left, right = ([(a + b) / 2 for a, b in c] for c in take.contacts)
    found = []
    gaps = np.diff(right)
    usual = np.median(gaps)
    speeds = []
    for a, b in zip(right[:-1], right[1:]):
        inside = [m for m in left if a < m < b]
        if len(inside) != 1 or abs((b - a) / usual - 1) > 0.15 or a < 12 or b > take.n - 13:
            continue
        i, k = int(round(a)), int(round(b))
        go = flat(take.hips[k] - take.hips[i])
        face = yaw_of(take.face[i : k + 1].mean(0))
        heading = (np.degrees(yaw_of(go) - face) + 180) % 360 - 180
        off = abs((heading - way + 180) % 360 - 180)
        if off > 25:
            continue
        turned = abs(np.degrees(np.arcsin(np.clip(np.cross(take.face[i], take.face[k])[1], -1, 1))))
        seam = 0.0
        turn = -yaw_of(go)
        for n in ("knee_l", "knee_r", "ankle_l", "ankle_r", "elbow_l", "elbow_r", "wrist_l", "wrist_r", "neck", "hip_l"):
            p = [take.j[n][x] - take.hips[x] * [1, 0, 1] for x in (i, k)]
            v = [(take.j[n][x + 1] - take.j[n][x - 1]) * FPS / 2 for x in (i, k)]
            seam += np.linalg.norm(p[0] - p[1]) + 0.06 * np.linalg.norm(v[0] - v[1])
        middle = abs((inside[0] - a) / (b - a) - 0.5)
        found.append([seam + turned * 0.03 + off * 0.02 + middle * 4, i, k, np.linalg.norm(go) / (b - a) * FPS])
        speeds.append(found[-1][3])
    typical = np.median(speeds) if speeds else 0
    return sorted((c + 0.8 * abs(v / typical - 1), a, b) for c, a, b, v in found)


def nail(take, foot, a, b, spans):
    """Places of the heel of a foot on the ground, its heading, pitch and lift, from frame a to b."""
    f = take.feet[foot]
    face = lambda yaw: np.stack([np.sin(yaw), 0 * yaw, np.cos(yaw)], -1)
    yaw, pitch, middle = f["yaw"].copy(), f["pitch"].copy(), f["middle"]
    toe = face(yaw) * np.cos(pitch)[:, None] - UP * np.sin(pitch)[:, None]
    heel = np.where(pitch[:, None] > 0, middle + toe * sk.TOE - face(yaw) * legs.LENGTH, middle + toe * sk.HEEL)
    lift = f["high"].copy()
    place, course, low = heel.copy(), yaw.copy(), lift.copy()
    last = None
    for s, e in spans:
        spot, way = np.median(heel[s:e], axis=0), np.median(f["real"][s:e])
        if last is None:
            place[:s] += spot - heel[s]
            course[:s] += way - yaw[s]
            low[:s] -= lift[s]
        else:
            # In the air what was moved at one step becomes, little by little, what was moved at the next one
            e0, spot0, way0 = last
            k = ease((np.arange(e0, s) - e0 + 1) / (s - e0 + 1))
            place[e0:s] += (spot0 - heel[e0 - 1]) * (1 - k)[:, None] + (spot - heel[s]) * k[:, None]
            course[e0:s] += (way0 - yaw[e0 - 1]) * (1 - k) + (way - yaw[s]) * k
            low[e0:s] -= lift[e0 - 1] * (1 - k) + lift[s] * k
        place[s:e], course[s:e], low[s:e] = spot, way, 0
        last = (e, spot, way)
    e0, spot0, way0 = last
    place[e0:] += spot0 - heel[e0 - 1]
    course[e0:] += way0 - yaw[e0 - 1]
    low[e0:] -= lift[e0 - 1]
    # A foot in the air skims the ground: it goes a little higher, so that it never drags
    air = np.ones(len(low), bool)
    for s, e in spans:
        air[s:e] = False
    since = np.zeros(len(low))
    for x in (range(1, len(low)), range(len(low) - 2, -1, -1)):
        count = np.zeros(len(low))
        for i in x:
            count[i] = count[i - x.step] + 1 if air[i] else 0
        since = count if x.step > 0 else np.minimum(since, count)
    low = np.where(air, np.maximum(low, 0.011 + 0.003 * np.minimum(since, 5)), 0)
    return [place * [1, 0, 1], course, pitch, low]


def close(x, when=None):
    """Spreads along the clip what is missing for the last frame to be the first one, or only along the frames `when`."""
    k = np.linspace(-0.5, 0.5, len(x))
    if when is not None and when.sum() > 2:
        k = np.r_[0, np.cumsum(when[1:] | when[:-1])]
        k = k / k[-1] - k[len(k) // 2] / k[-1]
    return x - k.reshape((-1,) + (1,) * (x.ndim - 1)) * (x[-1] - x[0])


def close_turn(q):
    q = sk.smooth_signs(q)
    if (q[0] * q[-1]).sum() < 0:
        raise ValueError("a turn does not close")
    return unit(close(q))


def cut(take, a, b, moves, pace=None, bend=0.003):
    """Hips and rotations of the clip between two moments, in frames with decimals."""
    # At the speed of the game the steps have the length and the time of `gait.rs`
    meters = 0.8 + 0.5 * pace if pace else None
    count = int(round(meters / pace * FPS if pace else b - a)) + 1
    grab = lambda x: resample(x, FPS, count, a, b)
    j = {n: grab(v) for n, v in take.j.items() if n != "turn_head"}
    face = yaw_of(grab(take.face).mean(0))
    turn = sk.qaxis(UP, np.array(-face))
    level = lambda v: sk.qrot(turn, v)
    hips = level(grab(take.hips))
    feet = []
    for foot in (0, 1):
        spans = take.contacts[foot] if moves else [(0, take.n)]
        place, course, pitch, low = nail(take, foot, a, b, spans)
        if not moves:
            pitch = pitch * 0
        low = grab(low)
        # Halfway between the ground and the air is the air
        low = np.where(low > 1e-5, np.maximum(low, 0.011), 0)
        feet.append([level(grab(place)), grab(course) - face, grab(pitch), low])
    # The right foot is down at both ends: that is exactly what the clip walks
    go = feet[1][0][-1] - feet[1][0][0] if moves else np.zeros(3)
    distance, heading = np.linalg.norm(go), yaw_of(go) if moves else 0.0
    walked = go * np.linspace(0, 1, count)[:, None]
    ahead = go / max(distance, 1e-6)
    longer = meters / distance - 1 if pace else 0.0
    distance *= 1 + longer
    hips = close(hips - walked)
    middle = hips.mean(0) * [1, 0, 1]
    hips = hips - middle
    rot = np.zeros((count, sk.BONES, 4))
    side, up = level(unit(j["hip_l"] - j["hip_r"])), level(unit(j["neck"] - grab(take.hips)))
    frame = lambda y, x: sk.qmat(np.stack([np.cross(y, unit(np.cross(x, y))), y, unit(np.cross(x, y))], -1))
    # In the game the legs hang from hips that are level and look ahead
    rot[:, sk.HIPS] = [0, 0, 0, 1]
    rot[:, sk.BODY] = close_turn(frame(up, level(unit(j["shoulder_l"] - j["shoulder_r"]))))
    rot[:, sk.HEAD] = close_turn(sk.qmul(turn, unit(grab(take.j["turn_head"]))))
    legs_of = []
    for foot, name in enumerate("lr"):
        place, course, pitch, low = feet[foot]
        air = low > 1e-6
        course = close(course, air)
        toward = np.stack([np.sin(course), 0 * course, np.cos(course)], -1)
        # The knee goes where it went, seen from the line between the hip and the ankle
        h, n, c = (level(j[f"{x}_{name}"]) for x in ("hip", "knee", "ankle"))
        line = unit(c - h)
        out = (n - h) - line * ((n - h) * line).sum(-1, keepdims=True)
        bent = np.clip(np.linalg.norm(out, axis=-1, keepdims=True) / 0.06, 0, 1)
        front = unit(close(unit(unit(out) * bent + toward * (1.02 - bent))))
        under = close(place - walked, air) - middle
        under = under + ahead * (under @ ahead)[:, None] * longer
        legs_of.append([under + UP * np.maximum(close(low, air), 0)[:, None], toward, close(pitch), front])
    bones = ((1, sk.LT, sk.LS, sk.LO), (-1, sk.RT, sk.RS, sk.RO))
    hip_of = lambda s: hips + sk.qrot(rot[:, sk.HIPS], [s * sk.HIP_X, 0, 0])
    around = lambda x, f: f(np.concatenate([x[-9:-1], x, x[1:9]]))[8:-8]
    soft = lambda x: around(x, lambda v: np.convolve(v, np.hanning(9) / 4, "same"))
    for _ in range(16):
        most = drop = 0.0
        for (s, t, k, o), leg in zip(bones, legs_of):
            place, toward, pitch, front = leg
            sole, toe = legs.sole(place, toward, pitch)
            hip = hip_of(s)
            # A leg that does not reach its foot on the ground brings the hips down
            aside = np.linalg.norm(flat(sole - hip), axis=1)
            level_max = sole[:, 1] + np.sqrt(np.maximum((legs.REACH - bend) ** 2 - aside**2, 0))
            drop = np.maximum(drop, np.where(place[:, 1] < 1e-4, hip[:, 1] - level_max, 0))
            rot[:, t], rot[:, k], rot[:, o] = legs.leg_to(hip, front, sole, toe)
            # An ankle does not bend that much with a boot: the heel comes up instead
            bent = check.bend(rot[:, k], rot[:, o], -1)
            over = np.maximum(bent - 24, 0) + np.minimum(bent + 62, 0)
            leg[2] = pitch + np.radians(soft(over))
            most = max(most, abs(over).max())
        if drop.max() > 1e-4:
            wide = around(np.maximum(drop, 0), lambda v: np.array([v[max(i - 3, 0) : i + 4].max() for i in range(len(v))]))
            hips = hips - UP * soft(wide)[:, None]
        elif most < 0.5:
            break
    chest = rot[:, sk.BODY]
    for name, s, u, h, f in (("r", -1, sk.RU, sk.RH, sk.RF), ("l", 1, sk.LU, sk.LH, sk.LF)):
        a1, a2, a3 = (level(j[f"{x}_{name}"]) for x in ("shoulder", "elbow", "wrist"))
        upper, fore = unit(a2 - a1), unit(a3 - a2)
        # The hinge of the elbow: its back looks away from where the forearm bends to
        out = fore - upper * (fore * upper).sum(-1, keepdims=True)
        bent = np.clip(np.linalg.norm(out, axis=-1, keepdims=True) / 0.25, 0, 1)
        ahead = sk.qrot(chest, [0, 0, 1])
        pole = -unit(unit(out) * bent + ahead * (1.02 - bent))
        palm = sk.qrot(chest, [-s, 0, 0.3])
        arm = sk.limb(upper, pole)
        # The hinge keeps the side of the arm however much it bends
        hinge = sk.limb(fore, np.cross(sk.qrot(arm, [1.0, 0, 0]), -fore))
        rot[:, u], rot[:, h], rot[:, f] = (close_turn(q) for q in (arm, hinge, sk.limb(fore, palm)))
    duty = np.mean([(leg[0][:, 1] < 1e-4).mean() for leg in legs_of])
    return hips, rot, distance, heading, duty


def idle(take):
    """The stretch of 2.5 to 5 seconds that moves least and closes best."""
    best = (9e9, 0, 0)
    names = ("neck", "wrist_l", "wrist_r", "elbow_l", "elbow_r", "pelvis", "knee_l", "knee_r")
    for size in range(150, min(301, take.n - 30), 30):
        for i in range(12, take.n - size - 12, 10):
            k = i + size
            c = sum(np.linalg.norm(take.j[n][i] - take.j[n][k]) + 0.15 * FPS / 2 * np.linalg.norm(take.j[n][i + 1] - take.j[n][i - 1] - take.j[n][k + 1] + take.j[n][k - 1]) for n in names)
            steps = sum(np.ptp(take.j[n][i:k:8], axis=0).max() for n in ("ankle_l", "ankle_r"))
            best = min(best, (c + 5 * steps, i, k))
    return best


def convert(name, sources, blender):
    source, free, opts = CLIPS[name]
    if source[1] == "_":
        joints, fps = read_fbx(sources / "rocketbox" / f"{source}.max.fbx", blender)
    else:
        style, kind = source.split("_")
        with open(sources / "100style" / "Frame_Cuts.csv") as f:
            row = next(r for r in csv.DictReader(f) if r["STYLE_NAME"] == style)
        first, last = int(row[kind + "_START"]), int(row[kind + "_STOP"])
        joints, fps = read_bvh(sources / "100style" / f"{source}.bvh", first, last if kind == "SW" else min(last, first + 60 * 60))
    if opts.get("mirror"):
        other = lambda n: n[:-1] + {"l": "r", "r": "l"}[n[-1]] if n[-2:] in ("_l", "_r") else n
        joints = {other(n): v * ([-1, 1, 1] if n != "turn_head" else [1, -1, -1, 1]) for n, v in joints.items()}
    take = Take(joints, fps, opts.get("cut", 9.0))
    path = OUT / f"{name}.clip"
    OUT.mkdir(parents=True, exist_ok=True)
    moves = "way" in opts
    tries = cycles(take, opts["way"])[:40] if moves else [idle(take)]
    if not tries:
        return f"FAIL  {name}: no cycle found ({len(take.contacts[0])} and {len(take.contacts[1])} contacts, {take.moves:.2f} m/s)"
    trial, why, best, line = path.with_suffix(".new.clip"), [], 9e9, ""
    for cost, a, b in tries:
        try:
            hips, rot, distance, heading, duty = cut(take, a, b, moves, opts.get("pace"), opts.get("bend", 0.003))
        except ValueError as e:
            why.append(str(e))
            continue
        sk.write_clip(trial, hips, rot, FPS, True, free, distance, heading, duty)
        found, _ = check.measure(check.Motion(trial))
        bad = {n: v for n, v in found.items() if not v[2]}
        if not bad:
            # Of those that pass, the one that is farthest from the limits: the game mixes and turns it
            close_to = max(found[n][0] / found[n][1] for n in ("knee speed", "slide", "hip back", "snap") if n in found)
            if close_to < best:
                best = close_to
                trial.replace(path)
                line = f"PASS  {name}: {(len(hips) - 1) / FPS:.2f} s, {distance:.2f} m to {np.degrees(heading):.0f} degrees at {distance / (len(hips) - 1) * FPS:.2f} m/s, slide {found['slide'][0]:.1f} mm, knee {found['knee speed'][0]:.0f}, snap {found['snap'][0]:.1f}, scale {take.scale:.2f}"
            continue
        why.append(f"{distance / (len(hips) - 1) * FPS:.2f} m/s: " + ", ".join(f"{n} {v[0]:.1f}/{v[1]:.0f}" for n, v in bad.items()))
    trial.unlink(missing_ok=True)
    if line:
        return line
    return f"FAIL  {name}: {len(tries)} tried. " + " | ".join(why[:4])


if __name__ == "__main__":
    args = argparse.ArgumentParser(description="Captured motion to .clip")
    args.add_argument("sources", type=Path)
    args.add_argument("names", nargs="*")
    args.add_argument("--blender", default="blender")
    a = args.parse_args()
    lines = [convert(n, a.sources, a.blender) for n in a.names or CLIPS]
    print("\n".join(lines))
    sys.exit(any(x.startswith("FAIL") for x in lines))
