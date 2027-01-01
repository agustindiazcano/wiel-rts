"""Generate deterministic capture scripts for the runtime animation demos.

Run the generated script with --headless, --exit-after-script and an empty
--maps folder. Encode each numbered image sequence at 24 fps. Set WIEL_SEED=0.
"""
import argparse
from pathlib import Path


FPS = 24


def capture(prefix, count, step, out, camera, events):
    """Advance by two simulation ticks between successive output frames."""
    for frame in range(count):
        for command in events.get(frame, ()):
            print(command)
        for command in camera(frame):
            print(command)
        if frame % step == 0:
            print(f"screenshot {out}/{prefix}-{frame:03d}.png")
        else:
            print("frames 1")


def rex_camera(frame):
    time = frame / FPS
    # Lead a walking Rex by a fraction of its body length. The low camera
    # holds the snout, the stance foot, and the tail in the same composition.
    center = -16 + 5.0 * max(0.0, time - 0.17)
    return [f"cam pose 8.4 4.45 {center + 3.65:.3f} 0 3.30 {center + 0.05:.3f}"]


def soldier_camera(_frame):
    return ["cam side 3.05", "aim 0 torso"]


def prone_demo(step, out):
    print(f"""make new 1 small flat grass 8
make set enemy_waves off
make unit start 0 0
editor off
quiet
allies off
god on
hud off
gfx photoreal
tod day
tp 0 0
outfit marine
weapon 2
foe brute 0 24
cam shoulder
look 0 0
yaw 0
stance stand
sights on
fixeddt {1 / (2 * FPS):.7f}
cam lens 46 0.06
cam pose 4.15 2.95 0.65 0 2.50 0.20
frames 12""")
    capture("stand-to-prone", 96, step, out, lambda _: ["aim 0 torso"], {
        19: ("fire on",),
        22: ("stance crouch",),
        28: ("stance prone",),
        50: ("fire off",),
        65: ("fire on",),
        74: ("fire off",),
    })
    print("fire off\nsights off\nstats")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--step", type=int, default=1, help="capture every Nth frame for a quick review")
    parser.add_argument("--scene", choices=("locomotion", "stand-to-prone"), default="locomotion")
    args = parser.parse_args()
    out = args.output.as_posix()
    if args.step < 1 or any(character.isspace() for character in out):
        parser.error("use a positive step and an output path without spaces")
    args.output.mkdir(parents=True, exist_ok=True)
    if args.scene == "stand-to-prone":
        prone_demo(args.step, out)
        return

    print("""make new 1 small flat grass 8
make set enemy_waves off
make unit start 0 22
editor off
quiet
allies off
god on
hud off
gfx photoreal
tod day
tp 0 22
foe rex 0 -16""")
    # Both screenshot and frames 1 yield, then hold the next console tick.
    print(f"fixeddt {1 / (2 * FPS):.7f}")
    print("cam lens 47 0.06")
    capture("rex", 108, args.step, out, rex_camera, {})
    print("""stats
quiet
allies off
tp 0 -12
outfit marine
weapon 2
foe soldier 0 23
cam free
cam shoulder
look 0 0
yaw 0
mouse 0.5 0.5
key caps on
frames 1
key caps off
key w on
frames 3""")
    capture("soldier", 120, args.step, out, soldier_camera, {
        28: ("sights on",),
        53: ("fire on",),
        65: ("fire off",),
        82: ("fire on",),
        97: ("fire off",),
        110: ("sights off",),
    })
    print("fire off\nsights off\nkey w off\nstats")


if __name__ == "__main__":
    main()
