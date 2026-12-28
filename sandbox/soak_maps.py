"""Changes maps for several rounds without a window and checks that the memory comes back.

    python sandbox/soak_maps.py path/to/wiel_rts.exe [ROUNDS] [SECONDS_PER_MAP]

The first round is not compared: it still holds memory of the start, and fills the caches that stay. Every round after
the second is compared with that one, map by map: private memory of the process and bytes on the GPU. Only growth
over 5 % fails: some 66 MB of the start go back to the system at any moment, and that is not a leak.
"""
import re
import subprocess
import sys
import tempfile
from pathlib import Path

MAPS = ["bigcity", "town", "dday", "hollow", "vault"]
LIMIT = 0.05


def script(rounds, seconds):
    lines = ["god on", "hud on", "fixeddt 0.016"]
    for _ in range(rounds):
        for name in MAPS:
            lines += [f"map {name}", "skip"]
            for mode in ("toaster", "medium"):
                lines += [f"gfx {mode}", "spawn 40", f"frames {int(seconds * 30)}"]
            lines += ["stats"]
    return "\n".join(lines + ["quit"])


def main():
    exe = Path(sys.argv[1]).resolve()
    rounds = max(int(sys.argv[2]) if len(sys.argv) > 2 else 4, 3)
    seconds = float(sys.argv[3]) if len(sys.argv) > 3 else 2.0
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder, "soak.txt")
        file.write_text(script(rounds, seconds))
        maps = Path(folder, "maps")
        maps.mkdir()
        args = [exe, "--headless", "--mute", "--script", file, "--exit-after-script", "--maps", maps]
        run = subprocess.run(args, capture_output=True, text=True, errors="replace")
    seen = [[float(v) for v in m] for m in re.findall(r"\[console\] memory resident_mb=\S+ private_mb=(\S+) free_mb=\S+ gpu_mb=(\S+)", run.stdout)]
    if run.returncode or len(seen) != rounds * len(MAPS):
        print(run.stdout[-2000:], run.stderr[-2000:])
        sys.exit(f"the game ended with {run.returncode} after {len(seen)} maps")
    failed = False
    print(f"{'map':10}{'round':>6}{'private MB':>12}{'change':>9}{'GPU MB':>9}{'change':>9}")
    for i, (ram, gpu) in enumerate(seen):
        base = seen[len(MAPS) + i % len(MAPS)]
        change = [ram / base[0] - 1, gpu / base[1] - 1]
        bad = i >= len(MAPS) and any(c > LIMIT for c in change)
        failed |= bad
        print(f"{MAPS[i % len(MAPS)]:10}{i // len(MAPS) + 1:6}{ram:12.1f}{change[0]:9.1%}{gpu:9.1f}{change[1]:9.1%}{'  <-- grows over 5 %' if bad else ''}")
    sys.exit(1 if failed else 0)


main()
