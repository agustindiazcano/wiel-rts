"""Meter of motion: says with numbers whether a clip, or somebody recorded in the game, moves well.

    python tools/motion/check.py FILE.. [--quiet]

FILE is a `.clip` (see skeleton.py) or what `motion record` of the console writes. It ends with an
error if any of them fails. The limits are those of section 6 of docs/ANIMATION_AND_MODELS_RESEARCH.md.
**Nobody loosens a limit so that something passes**: the motion is what changes.

- slide:   what a planted foot moves over the ground. A foot is planted while its lowest point is within
           1 cm of it. The sole may roll from heel to toe: only the end that stays still counts.
- ground:  how far the soles go under it, or both feet over it when nobody runs.
- loop:    the last frame of a clip against the first one, and its speed.
- snap:    speed of the knees, and frames that go much faster than their neighbors.
- joints:  angles against those of people. `back`: knees and elbows that bend the wrong way.
- bones:   length of each bone.
- hands:   from the palms to the weapon, when it is held.
"""

import argparse
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import skeleton as sk

PLANTED = 0.010
SLIDE, SKATE = 0.010, 0.03  # m in a contact, m/s on average while planted
GROUND = 0.010
LOOP_ANGLE, LOOP_MOVE, LOOP_JUMP = 1.0, 0.005, 3.0
KNEE_WALK, KNEE_SPRINT = 600.0, 1200.0
SPIKE, SPIKE_FLOOR = 3.0, 240.0
BACK = 5.0
# Averages of the CDC; it fails 15 degrees over them.
JOINTS = {"hip bend": 130, "hip back": 17, "knee": 138, "toe up": 13, "toe down": 55, "elbow": 145}
MARGIN = 15.0
BONE = 0.001
HAND = 0.010
RUNS = 2.2  # m/s; from here on both feet may be in the air


class Motion:
    """Joints in the world, n frames."""

    def __init__(self, path):
        self.loop = self.held = None
        self.stretch = 0.0
        if Path(path).suffix == ".clip":
            c = sk.read_clip(path)
            n = len(c["hips"])
            self.t = np.arange(n) / c["fps"]
            pos, rot = sk.forward(c["hips"], c["rot"]), c["rot"]
            if c["distance"]:
                way = np.array([np.sin(c["heading"]), 0, np.cos(c["heading"])])
                pos = pos + (way * np.linspace(0, c["distance"], n)[:, None])[:, None]
            self.soles = sk.soles(pos, rot)
            self.floor = np.zeros(n)
            self.speed = c["distance"] / self.t[-1]
            if c["loop"]:
                self.loop = c
        else:
            with open(path) as f:
                if f.readline().strip() != "motion 1":
                    raise ValueError(f"{path}: not a recording")
                rows = [np.array(line.split(), float) for line in f if line.strip()]
            if len(rows) < 10 or any(len(r) not in (161, 167) for r in rows):
                raise ValueError(f"{path}: cut short, record it again")
            self.t = np.array([r[0] for r in rows])
            ground = np.array([r[1:4] for r in rows])
            m = np.array([r[5:161] for r in rows]).reshape(-1, 13, 4, 3)
            pos, axes = m[:, :, 3], m[:, :, :3]
            # As they are drawn: the front of a shin is that of its boot (see legs.py)
            self.soles = np.stack([np.stack([pos[:, k] - axes[:, k, 1] * (sk.SHIN + sk.BOOT) + axes[:, k, 2] * z for z in (sk.HEEL, sk.TOE)], 1) for k in (sk.LS, sk.RS)], 1)
            rot = np.zeros((len(m), sk.BONES, 4))
            for k in range(13):
                rot[:, k] = sk.limb(-axes[:, k, 1], axes[:, k, 2])
            for shin, thigh, foot in ((sk.LS, sk.LT, sk.LO), (sk.RS, sk.RT, sk.RO)):
                toe, side = axes[:, shin, 2], axes[:, shin, 0]
                rot[:, foot] = sk.limb(np.cross(side, toe), toe)
                # The knee is a hinge, so the shin has the side of its thigh
                rot[:, shin] = sk.limb(-axes[:, shin, 1], np.cross(axes[:, thigh, 0], axes[:, shin, 1]))
            self.stretch = np.abs(np.linalg.norm(axes[:, :, 1], axis=-1) - 1).max()
            self.floor = ground[:, 1]
            self.speed = np.linalg.norm(np.diff(ground[:, [0, 2]], axis=0), axis=1).sum() / max(self.t[-1] - self.t[0], 1e-6)
            if all(len(r) == 167 for r in rows):
                self.held = np.array([r[161:] for r in rows]).reshape(-1, 2, 3)
        self.pos, self.rot = pos, sk.smooth_signs(rot)

    def at(self, bone, point):
        return self.pos[:, bone] + sk.qrot(self.rot[:, bone], np.array(point, float))


def bend(upper, lower, hinge):
    """Degrees between two bones around the hinge of the first one: positive as a knee does."""
    rel = sk.qmul(sk.qconj(upper), lower)
    d = sk.qrot(rel, [0, -1, 0])
    return np.degrees(np.arctan2(-d[:, 2] * hinge, -d[:, 1]))


def runs(mask):
    edges = np.flatnonzero(np.diff(np.r_[False, mask, False].astype(int)))
    return edges.reshape(-1, 2)


def measure(m):
    """Dictionary of (value, limit, passes, unit) and list of warnings."""
    out, warn = {}, []
    dt = np.diff(m.t)
    worst = lambda name, value, limit, unit: out.__setitem__(name, (value, limit, bool(value <= limit), unit))

    # Feet
    per_contact, moved, held, planted_any, lowest = [], 0.0, 0.0, np.zeros(len(m.t), bool), np.inf
    for foot in (0, 1):
        ends = m.soles[:, foot]
        high = ends[:, :, 1] - m.floor[:, None]
        lowest = min(lowest, high.min())
        down = high < PLANTED
        planted_any |= down.any(1)
        step = np.linalg.norm(np.diff(ends[:, :, [0, 2]], axis=0), axis=-1)
        # Only an end that is down before and after can hold the foot
        both = down[1:] & down[:-1]
        slip = np.where(both, step, np.inf).min(1)
        on = np.isfinite(slip)
        for a, b in runs(on):
            per_contact.append(slip[a:b].sum())
        moved, held = moved + slip[on].sum(), held + dt[on].sum()
    # A recording may start or end in the middle of a step: that part counts as it is.
    worst("slide", max(per_contact, default=0.0) * 1000, SLIDE * 1000, "mm in a contact")
    worst("skate", moved / max(held, 1e-6) * 100, SKATE * 100, "cm/s while planted")
    worst("under", max(0.0, -lowest) * 1000, GROUND * 1000, "mm under the ground")
    if m.speed < RUNS:
        worst("air", (~planted_any).sum(), 0, "frames without a foot on the ground")
    m.contacts = per_contact
    if not per_contact:
        out["contacts"] = (0, 1, False, "contacts found")

    # Joints
    ahead = {s: bend(m.rot[:, sk.HIPS], m.rot[:, t], -1) for s, t in (("left", sk.LT), ("right", sk.RT))}
    knees = {s: bend(m.rot[:, t], m.rot[:, k], 1) for s, t, k in (("left", sk.LT, sk.LS), ("right", sk.RT, sk.RS))}
    elbows = {s: bend(m.rot[:, u], m.rot[:, h], -1) for s, u, h in (("left", sk.LU, sk.LH), ("right", sk.RU, sk.RH))}
    feet = {s: bend(m.rot[:, k], m.rot[:, f], -1) for s, k, f in (("left", sk.LS, sk.LO), ("right", sk.RS, sk.RO))}
    top = lambda d, sign=1: max((sign * v).max() for v in d.values())
    for name, value in (("hip bend", top(ahead)), ("hip back", top(ahead, -1)), ("knee", top(knees)), ("toe up", top(feet)), ("toe down", top(feet, -1)), ("elbow", max(abs(v).max() for v in elbows.values()))):
        worst(name, value, JOINTS[name] + MARGIN, "degrees")
        if JOINTS[name] < value <= JOINTS[name] + MARGIN:
            warn.append(f"{name} {value:.0f} is over the average of people ({JOINTS[name]})")
    worst("back", max(top(knees, -1), 0.0), BACK, "degrees the wrong way")

    # Speeds
    limit = np.interp(m.speed, [1.6, 5.4], [KNEE_WALK, KNEE_SPRINT])
    fast = {s: np.abs(np.diff(k)) / dt for s, k in knees.items()}
    worst("knee speed", max(v.max() for v in fast.values()), limit, "degrees/s")
    turn = sk.angle_between(m.rot[1:], m.rot[:-1]) / dt[:, None]
    # One frame out of place makes two fast steps, going and coming back: the neighbors are two steps away
    around = np.maximum(np.maximum(turn[:-4], turn[4:]), SPIKE_FLOOR)
    worst("snap", (turn[2:-2] / around).max() if len(turn) > 4 else 0.0, SPIKE, "times its neighbors")

    # Bones
    chain = [(sk.LT, sk.LS, sk.THIGH), (sk.RT, sk.RS, sk.THIGH), (sk.LU, sk.LH, sk.UPPER_ARM), (sk.RU, sk.RH, sk.UPPER_ARM)]
    worst("bones", max(np.abs(np.linalg.norm(m.pos[:, a] - m.pos[:, b], axis=1) / size - 1).max() for a, b, size in chain) * 100 + m.stretch * 100, BONE * 100, "% of their length")

    if m.held is not None:
        palms = [m.at(f, [0, -(sk.FOREARM + sk.PALM), 0.030]) for f in (sk.RF, sk.LF)]
        worst("hands", max(np.linalg.norm(p - m.held[:, k], axis=1).max() for k, p in enumerate(palms)) * 1000, HAND * 1000, "mm from the weapon")

    if m.loop:
        r, h = m.rot, m.loop["hips"]
        worst("loop angle", sk.angle_between(r[0], r[-1]).max(), LOOP_ANGLE, "degrees")
        worst("loop move", np.linalg.norm(h[0] - h[-1]) * 1000, LOOP_MOVE * 1000, "mm")
        # Across the seam nothing changes its speed more than anywhere else in the clip.
        w = np.concatenate([r[:-1], r[:2] * np.sign((r[0] * r[-1]).sum(-1, keepdims=True))])
        rel = sk.qmul(sk.qconj(w[:-1]), w[1:])
        spin = 2 * np.degrees(rel[..., :3] * np.sign(rel[..., 3:])) / dt[0]
        jump = np.linalg.norm(np.diff(spin, axis=0), axis=-1)
        worst("loop speed", (jump[-1] / np.maximum(np.percentile(jump[:-1], 95, axis=0), 30.0)).max(), LOOP_JUMP, "times the usual change of speed")
    return out, warn


def report(path, quiet=False):
    m = Motion(path)
    found, warn = measure(m)
    good = all(v[2] for v in found.values())
    slide = np.array(m.contacts or [0.0]) * 1000
    print(f"{'PASS' if good else 'FAIL'}  {Path(path).name}  {m.t[-1] - m.t[0]:.2f} s at {m.speed:.2f} m/s, {len(m.contacts)} contacts, slide median {np.median(slide):.1f} mm, worst {slide.max():.1f}")
    for name, (value, limit, ok, unit) in found.items():
        if not ok or not quiet:
            print(f"   {'ok ' if ok else 'BAD'} {name:<11}{value:9.2f}  limit {limit:g} {unit}")
    for w in warn:
        print(f"   warning: {w}")
    return good


if __name__ == "__main__":
    args = argparse.ArgumentParser(description="Meter of motion")
    args.add_argument("files", nargs="+")
    args.add_argument("--quiet", action="store_true", help="only what fails")
    a = args.parse_args()
    sys.exit(0 if all([report(f, a.quiet) for f in a.files]) else 1)
