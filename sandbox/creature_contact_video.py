"""Emit a deterministic side-view A/B sequence (24 fps) in Animation Lab."""
import argparse
from pathlib import Path

p = argparse.ArgumentParser(description=__doc__)
p.add_argument('output', type=Path)
p.add_argument('--lane', type=int, choices=range(4), default=0)
p.add_argument('--frames', type=int, default=192)
p.add_argument('--take', choices=('legacy', 'current', 'both'), default='both')
a = p.parse_args()
a.output.mkdir(parents=True, exist_ok=True)
x = 25 + a.lane * 5
print(f'map animlab\ncontactlab {a.lane} {a.take}\ngfx photoreal\ntod day\nhud off\nfixeddt 0.0208333333\ncam lens 40 0.06')
for frame in range(a.frames):
    # The screenshot command yields one additional frame; two simulation
    # ticks per image give a 24 fps real-time playback at 1/48 s per tick.
    t = (frame + 0.5) / 24
    half, travel, start, length = (6, 4.5, 4, 24) if a.lane == 3 else (8, 6, 8, 16)
    t %= half * 2
    reverse = t >= half
    u = min(1, max(0, (t % half - 1) / travel))
    e = u*u*(3-2*u)
    z = start + length * (1-e if reverse else e)
    # Close three-quarter profile; single takes share identical camera poses.
    dist = 5.4 if a.lane in (0, 1) else 4.6
    if a.take == 'both':
        print(f'cam pose {x-4.5:.3f} 2.8 {z+6.8:.3f} {x:.3f} 0.95 {z:.3f}')
    else:
        print(f'cam pose {x-dist:.3f} 1.65 {z+1.8:.3f} {x:.3f} 0.85 {z:.3f}')
    print(f'screenshot {a.output.as_posix()}/frame-{frame:04}.png')
print('stats\nquit')
