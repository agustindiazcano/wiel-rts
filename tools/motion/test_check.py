"""The meter approves a good walk and a good run, and rejects each copy broken on purpose, for its reason.

    python tools/motion/test_check.py [GOOD.clip ..]
"""

import os
import sys
import tempfile

import numpy as np

import check
import legs
import skeleton as sk


def spin(c, bone, frames, degrees, axis=(1, 0, 0)):
    turn = sk.qaxis(axis, np.radians(np.broadcast_to(degrees, len(range(*frames.indices(len(c["rot"])))))))
    c["rot"][frames, bone] = sk.qmul(c["rot"][frames, bone], turn)


def slides(c):
    c["distance"] *= 1.10


def sinks(c):
    c["hips"][:, 1] -= 0.03


def floats(c):
    c["hips"][:, 1] += 0.03


def snaps(c):
    spin(c, sk.BODY, slice(20, 21), 25)


def kicks(c):
    # The knee goes and comes back within four frames
    spin(c, sk.LS, slice(20, 24), [12, 40, 40, 12])


def bends_back(c):
    c["rot"][:, sk.LS] = sk.qmul(c["rot"][:, sk.LT], sk.qaxis([1, 0, 0], np.radians(np.full(len(c["rot"]), -12.0))))


def splits(c):
    spin(c, sk.RT, slice(None), 60)


def does_not_close(c):
    n = len(c["rot"])
    spin(c, sk.HEAD, slice(None), np.linspace(0, 6, n))


def jumps_at_the_seam(c):
    # It closes, but it arrives turning one way and leaves turning the other
    n = len(c["rot"])
    spin(c, sk.BODY, slice(None), 25 * np.abs(np.sin(np.linspace(0, np.pi, n))))


BROKEN = {
    slides: "slide", sinks: "under", floats: "contacts", snaps: "snap", kicks: "knee speed", bends_back: "back",
    splits: "hip back", does_not_close: "loop angle", jumps_at_the_seam: "loop speed",
}


def verdict(path):
    found, _ = check.measure(check.Motion(path))
    return {k for k, v in found.items() if not v[2]}


def main(good):
    failures = 0
    with tempfile.TemporaryDirectory() as folder:
        if not good:
            for name, speed, frames in (("walk", 1.5, 63), ("run", 3.55, 44)):
                hips, rot, distance = legs.walk(speed, frames)
                good.append(os.path.join(folder, f"{name}.clip"))
                sk.write_clip(good[-1], hips, rot, 60, True, False, distance, 0.0)
        for path in good:
            bad = verdict(path)
            print(f"{os.path.basename(path)}: {'approved' if not bad else 'WRONGLY REJECTED: ' + ', '.join(sorted(bad))}")
            failures += bool(bad)
            for breaks, reason in BROKEN.items():
                c = sk.read_clip(path)
                breaks(c)
                copy = os.path.join(folder, "broken.clip")
                sk.write_clip(copy, c["hips"], c["rot"], c["fps"], c["loop"], c["free"], c["distance"], c["heading"], c["duty"])
                bad = verdict(copy)
                # In a run both feet in the air are fine, but not for good
                caught = reason in bad
                print(f"   {breaks.__name__:<18} {'rejected' if caught else 'MISSED'}: {', '.join(sorted(bad)) or 'nothing'}")
                failures += not caught
        # Bones that stretch and hands off the weapon only exist in recordings
        c = sk.read_clip(good[0])
        pos, rot = sk.forward(c["hips"], c["rot"]), c["rot"]
        for name, reason in (("whole", None), ("stretches", "bones"), ("lets go", "hands")):
            p = pos.copy()
            if reason == "bones":
                p[:, sk.LS, 1] -= 0.004
            palms = np.stack([p[:, f] + sk.qrot(rot[:, f], [0, -(sk.FOREARM + sk.PALM), 0.03]) for f in (sk.RF, sk.LF)], 1)
            if reason == "hands":
                palms[30:, 1, 0] += 0.02
            axes = np.stack([sk.qrot(rot, v) for v in np.eye(3)], 2)
            for shin, foot in ((sk.LS, sk.LO), (sk.RS, sk.RO)):
                axes[:, shin, 2] = axes[:, foot, 2]
            way = np.linspace(0, c["distance"], len(p))
            copy = os.path.join(folder, "copy.txt")
            with open(copy, "w") as f:
                f.write("motion 1\n")
                for k in range(len(p)):
                    m = np.concatenate([axes[k], (p[k] + [0, 0, way[k]])[:, None]], 1)
                    f.write(" ".join(f"{v:.6f}" for v in np.r_[k / c["fps"], 0, 0, way[k], 0, m[:13].ravel(), (palms[k] + [0, 0, way[k]]).ravel()]) + "\n")
            bad = verdict(copy)
            caught = (reason in bad) if reason else not bad
            print(f"recording that is {name}: {'as expected' if caught else 'WRONG'}: {', '.join(sorted(bad)) or 'approved'}")
            failures += not caught
    print("all good" if not failures else f"{failures} failures")
    return failures


if __name__ == "__main__":
    sys.exit(1 if main(sys.argv[1:]) else 0)
