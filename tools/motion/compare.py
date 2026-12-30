"""Compare two complete recordings of sandbox/motion_record.txt.

Run the original and candidate executables with the same script and fixed timestep;
retain each sandbox/out/motion directory. No limits in check.py are relaxed.
A candidate must not introduce new violations, or worsen the existing violations.
"""
import argparse
from pathlib import Path

from check import Motion, measure


def compare(before, after):
    good = True
    files = sorted(before.glob("*.txt"))
    if not files:
        raise ValueError(f"no motion recordings in {before}")
    if {p.name for p in files} != {p.name for p in after.glob("*.txt")}:
        raise ValueError("recording sets differ")
    for path in files:
        base, _ = measure(Motion(path))
        new, _ = measure(Motion(after / path.name))
        if base.keys() != new.keys():
            raise ValueError(f"{path.name}: measurement sets differ")
        regressions = []
        for name, (value, limit, passed, unit) in new.items():
            old, old_limit, old_passed, _ = base[name]
            if old_limit != limit and abs(old_limit - limit) > 0.1:
                raise ValueError(f"{path.name}: speed/limit differs for {name}")
            if not passed and (old_passed or value > old + 0.001 * max(1.0, abs(old))):
                regressions.append(name)
            print(f"{path.stem:14} {name:12} {old:10.3f} -> {value:10.3f} {unit}")
        if regressions:
            print(f"REGRESSION {path.name}: {', '.join(regressions)}")
            good = False
    return good


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    raise SystemExit(0 if compare(args.before, args.after) else 1)
