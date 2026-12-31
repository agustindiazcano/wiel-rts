"""Rocks for the map editor, each one a single mesh. Use it like props.py:

    python rocks.py SCULPTOR [NAME..]
"""
import math
import random

from props import Prop, main
from studio import ball, brick, f, join, layer, meet, relief, unit

ROUGH = "0.16*noise(0.7, 2) + 0.05*noise(2.3, 2) + 0.018*noise(7, 2)"
LAYERS = ROUGH + " - 0.05*line(every(y + noise(0.7, 1)*0.5, 0.55), 0.05)"


def split(shape, middle, size, cuts, seed, k=0.03):
    """Breaks a shape by planes around it, as stone breaks. `size` is half of what is left, by axis."""
    r = random.Random(seed)
    planes = []
    for i in range(cuts):
        a, up = i * 2.39996 + r.uniform(-0.4, 0.4), r.uniform(-0.35, 0.85)
        n = unit((math.cos(a) * math.sqrt(1 - up * up), up, math.sin(a) * math.sqrt(1 - up * up)))
        far = math.sqrt(sum((c * s) ** 2 for c, s in zip(n, size))) * r.uniform(0.74, 0.96)
        planes.append(f(f"{n[0]:.4f}*(x - {middle[0]}) + {n[1]:.4f}*(y - {middle[1]}) + {n[2]:.4f}*(z - {middle[2]}) - {far:.4f}"))
    return meet(shape, *planes, k=k)


def look(m, base="#8D897F", moss=0.6):
    m.look("rock", base,
           layer("#6B675F", "step(0, 0.35, noise(1.7, 2))*0.55"),
           layer("#B2AC9E", "step(0.15, 0.5, noise(6, 2))*0.35"),
           layer("#5A673B", f"clamp((ny - 0.55)*2.2 + noise(2.6, 2)*0.9, 0, {moss})"),
           layer("#4E493F", "clamp(0.30 - y*0.9, 0, 0.6)"),
           layer(tone="1 + noise(22, 2)*0.20"))


def rock(m, shape, faces, cell, rough=ROUGH):
    m.solid(relief(shape, rough), "rock", cell, faces=faces, error=0.05, reach=6.0, material="rock", smooth=28)


def boulder():
    """3 m, to hide a man on foot."""
    m = Prop("Rock", "kit")
    look(m)
    rock(m, join(split(ball((0, 0.7, 0), (1.75, 1.75, 1.45)), (0, 0.7, 0), (1.5, 1.45, 1.2), 17, 4), split(ball((1.05, 0.25, 0.75), (0.95, 0.95, 0.9)), (1.05, 0.25, 0.75), (0.8, 0.75, 0.75), 13, 9), k=0.04), 1300, 0.06)
    return m


def rock_slab():
    """Layers that come out of a hill, 4 m wide and as high as the waist."""
    m = Prop("Rock", "kit")
    look(m, "#938B7B", 0.45)
    rock(m, join(brick((0, 0.15, 0), (1.95, 0.42, 1.25), 0.12, (0, 6, 5)), brick((-0.25, 0.62, -0.15), (1.45, 0.26, 0.95), 0.10, (2, -9, 5)), brick((-0.45, 0.98, -0.2), (0.85, 0.17, 0.62), 0.08, (-3, 14, 6)), k=0.05), 1100, 0.06, LAYERS)
    return m


def rock_spire():
    """5 m high."""
    m = Prop("Rock", "kit")
    look(m, "#878177", 0.4)
    rock(m, join(split(brick((0.25, 1.9, 0), (1.3, 3.4, 1.1), 0.2, (3, 20, 7)), (0.25, 1.0, 0), (1.25, 4.2, 1.05), 20, 3), split(brick((-0.95, 0.9, 0.25), (1.0, 2.2, 0.9), 0.2, (-4, 50, -9)), (-0.95, 0.4, 0.25), (0.95, 2.9, 0.9), 17, 12), split(brick((0.5, 0, -0.5), (1.8, 0.7, 1.3), 0.2, (4, 35, -5)), (0.5, 0, -0.5), (1.7, 0.7, 1.3), 13, 6), k=0.05), 1600, 0.07)
    return m


def rock_pile():
    """Small stones over 2.4 m."""
    m, r = Prop("Rock", "kit"), random.Random(8)
    look(m, "#918D83", 0.5)
    for k, (x, z, s) in enumerate([(0, 0, 0.52), (0.75, 0.25, 0.36), (-0.70, 0.35, 0.40), (0.25, -0.72, 0.33), (-0.55, -0.55, 0.27), (0.95, -0.50, 0.21), (-1.10, -0.10, 0.20), (0.30, 0.85, 0.25), (-0.30, 1.0, 0.16)]):
        half = (s, s * r.uniform(0.62, 0.8), s * r.uniform(0.7, 0.95))
        at = (x, s * 0.35, z)
        rock(m, split(ball(at, [1.25 * v for v in half]), at, half, 14, k + 20, 0.012), round(90 + 260 * s), 0.03, "0.03*noise(3, 2) + 0.010*noise(9, 2)")
    return m


if __name__ == "__main__":
    main([boulder, rock_slab, rock_spire, rock_pile])
