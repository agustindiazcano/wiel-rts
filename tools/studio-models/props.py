"""Bridges, piers and fences for the map editor. Each one is a single mesh.

    python props.py            writes target/studio-models/<name>.json
    python props.py SCULPTOR [NAME..]   also runs `wiel_studio sculpt`, into assets/models/studio

The origin of what crosses water is at the level of the water. The heights of the decks are those of
`src/game/models/studio_props.rs`: change both.
"""
import math
import random
import subprocess
import sys

from studio import ROOT, Model, arc, layer, rot

OUT = ROOT / "assets" / "models" / "studio"


class Prop(Model):
    """One bevel is enough: these are repeated along the whole map."""

    def box(self, *a, segments=1, **kw):
        super().box(*a, segments=segments, **kw)


def woods(m, tone="#7B6148", worn="#9A8568", painted=None):
    grain = layer(tone="1 + noise(26, 2)*0.16 - 0.25*line(every(ly + noise(3, 1)*0.05, 0.07), 0.006)")
    m.look("wood", painted or tone, layer(worn, "clamp(noise(4, 2)*0.6, 0, 0.45)"), grain)
    m.look("dark", "#55432F", layer(tone="1 + noise(18, 2)*0.2"), layer("#39402C", "clamp(0.5 - y*0.9, 0, 0.75)"))
    m.look("iron", "#3B3D40", layer("#6B4630", "clamp(noise(14, 2)*0.7, 0, 0.6)"))


def stones(m):
    m.look("stone", "#8C877C", layer("#6C685F", "step(0, 0.3, noise(2.2, 1))*0.5"), layer("#59643F", "clamp(0.35 - y*0.5 + noise(3, 2)*0.4, 0, 0.6)"), layer(tone="1 + noise(20, 2)*0.18"))
    m.look("cap", "#A19B8E", layer(tone="1 + noise(16, 2)*0.16"))


def slope(points, z):
    """Height at `z` along pairs of distance to the middle and height."""
    d = abs(z)
    for (a, ha), (b, hb) in zip(points, points[1:]):
        if d <= b:
            return ha + (hb - ha) * (d - a) / (b - a)
    return points[-1][1]


def plank_deck(m, wide, z0, z1, height, r, step=0.27):
    n = round((z1 - z0) / step)
    for k in range(n):
        z = z0 + (k + 0.5) * (z1 - z0) / n
        rise = (height(z + 0.1) - height(z - 0.1)) / 0.2
        m.box((wide + r.uniform(-0.05, 0.05), 0.07, step - 0.03), "wood", (r.uniform(-0.02, 0.02), height(z) - 0.035, z), turn=rot("x", -math.degrees(math.atan(rise)) + r.uniform(-0.5, 0.5)), material="wood", ao=0.7)


def beam(m, a, b, thick, look="dark", material="wood"):
    m.rod(a, b, thick, look, 8, material=material)


BRIDGE = [(0, 1.95), (4.6, 1.90), (7.0, 1.30)]


def bridge_wood():
    m, r = Prop("Bridge", "kit"), random.Random(3)
    woods(m)
    h = lambda z: slope(BRIDGE, z)
    plank_deck(m, 3.8, -7, 7, h, r)
    for s in (-1, 1):
        for a, b in ((-6.9, -4.6), (-4.6, 0), (0, 4.6), (4.6, 6.9)):
            beam(m, (s * 1.35, h(a) - 0.21, a), (s * 1.35, h(b) - 0.21, b), 0.14)
        posts = [-6.6, -4.6, -2.3, 0, 2.3, 4.6, 6.6]
        for z in posts:
            m.box((0.13, 1.15, 0.13), "wood", (s * 1.82, h(z) + 0.42, z), 0.012, material="wood")
        for a, b in zip(posts, posts[1:]):
            for up, t in ((0.98, 0.055), (0.52, 0.04)):
                beam(m, (s * 1.82, h(a) + up, a), (s * 1.82, h(b) + up, b), t, "wood")
        for z in (-4.6, 0, 4.6):
            beam(m, (s * 1.5, -5.5, z), (s * 1.35, h(z) - 0.1, z), 0.15)
    for z in (-4.6, 0, 4.6):
        beam(m, (-1.75, h(z) - 0.40, z), (1.75, h(z) - 0.40, z), 0.13)
        beam(m, (-1.45, -0.5, z), (1.4, h(z) - 0.5, z), 0.07)
        beam(m, (1.45, -0.5, z), (-1.4, h(z) - 0.5, z), 0.07)
    return m


STONE = [(0, 2.60), (3.0, 2.45), (6.0, 2.00), (9.0, 1.30)]


def bridge_stone():
    m = Prop("Bridge", "kit")
    stones(m)
    m.look("road", "#77736A", layer("#5F5B54", "step(0.1, 0.4, noise(5, 1))*0.6"), layer(tone="1 - 0.35*line(every(z, 0.42), 0.03) + noise(18, 2)*0.15"))
    top = [(-z, h) for z, h in STONE[::-1]] + STONE[1:]
    arch = arc((0, -0.6), 2.45, 0, 180, 14)
    low = [(9.0, -5.5), (2.45, -5.5)] + arch + [(-2.45, -5.5), (-9.0, -5.5)]
    side = [(z, h - 0.02) for z, h in top] + low
    m.prism(side, "side", -2.6, 2.6, "stone", material="stone", smooth=35)
    m.prism([(z, h) for z, h in top] + [(z, h - 0.12) for z, h in top[::-1]], "side", -2.2, 2.2, "road", material="stone", smooth=40, dice=1.0)
    for s in (-1, 1):
        a, b = sorted((s * 2.22, s * 2.62))
        m.prism([(z, h + 0.80) for z, h in top] + [(z, h - 0.1) for z, h in top[::-1]], "side", a, b, "stone", material="stone", dice=0.8, smooth=35)
        a, b = sorted((s * 2.16, s * 2.70))
        m.prism([(z, h + 0.94) for z, h in top] + [(z, h + 0.80) for z, h in top[::-1]], "side", a, b, "cap", material="stone", dice=1.0, smooth=35)
        for k in range(9):  # stones around the arch
            t = math.radians(180 * (k + 0.5) / 9)
            m.box((0.10, 0.46, 0.72), "cap", (s * 2.62, -0.6 + 2.68 * math.sin(t), 2.68 * math.cos(t)), 0.02, turn=rot("x", 90 - math.degrees(t)), material="stone")
        for z in (-8.8, 8.8):
            m.box((0.62, 2.5, 0.62), "stone", (s * 2.42, 1.35, z), 0.03, material="stone")
            m.box((0.74, 0.16, 0.74), "cap", (s * 2.42, 2.66, z), 0.03, material="stone")
    return m


def pier():
    m, r = Prop("Pier", "kit"), random.Random(8)
    woods(m, "#7F715E", "#A79A85")
    h = lambda z: 1.5
    plank_deck(m, 2.9, -6, 6, h, r)
    for x in (-1.0, 1.0):
        beam(m, (x, 1.31, -5.9), (x, 1.31, 5.9), 0.12)
    for z in (-5.6, -2.8, 0, 2.8, 5.6):
        for s in (-1, 1):
            tall = 2.15 if z != 0 else 1.7
            m.rod((s * 1.52, -5.5, z), (s * 1.50, tall, z), 0.14, "dark", 10, r2=0.12, material="wood")
            if tall > 2:
                m.rod((s * 1.50, 1.88, z), (s * 1.50, 2.0, z), 0.155, "#B9A87C", 10, material="cloth")
        beam(m, (-1.6, 1.15, z), (1.6, 1.15, z), 0.10)
    return m


def fence_wood():
    m, r = Prop("Fence", "kit"), random.Random(5)
    woods(m, "#86725A", "#A8977C")
    for x in (-1.47, 0, 1.47):
        m.box((0.13, 1.32, 0.13), "wood", (x, 0.60, 0), 0.015, turn=rot("z", r.uniform(-1.5, 1.5)), material="wood")
    for y in (0.38, 0.72, 1.06):
        for x in (-0.75, 0.75):
            m.box((1.56, 0.13, 0.045), "wood", (x, y + r.uniform(-0.012, 0.012), 0.085), 0.01, turn=rot("z", r.uniform(-1.0, 1.0)), material="wood")
    return m


def fence_picket():
    m, r = Prop("Fence", "kit"), random.Random(6)
    m.look("paint", "#E4E1D8", layer("#8F8676", "clamp(noise(7, 2)*0.8 - 0.25, 0, 0.7)"), layer("#6E7256", "clamp(0.22 - y*1.6, 0, 0.6)"))
    for y in (0.32, 0.78):
        m.box((3.0, 0.08, 0.04), "paint", (0, y, -0.035), 0.005, material="wood")
    for x in (-1.45, 1.45):
        m.box((0.10, 1.2, 0.10), "paint", (x, 0.55, -0.05), 0.01, material="wood")
    for k in range(20):
        x, t = -1.425 + k * 0.15, r.uniform(0.98, 1.02)
        m.prism([(x - 0.045, 0.08), (x + 0.045, 0.08), (x + 0.045, 0.95 * t), (x, 1.04 * t), (x - 0.045, 0.95 * t)], "front", -0.012, 0.012, "paint", material="wood")
    return m


def wall_stone():
    m, r = Prop("Wall", "kit"), random.Random(11)
    stones(m)
    m.box((2.9, 0.84, 0.30), "#4E4A42", (0, 0.40, 0), material="stone")
    y = 0.0
    for row, tall in enumerate((0.27, 0.24, 0.22, 0.17)):
        x = -1.5
        while x < 1.42:
            w = min(r.uniform(0.28, 0.52), 1.5 - x)
            w = w if 1.5 - x - w > 0.16 else 1.5 - x
            m.box((w - 0.02, tall - 0.015, 0.46 - row * 0.03 + r.uniform(-0.04, 0.04)), "stone", (x + w / 2, y + tall / 2, r.uniform(-0.015, 0.015)), 0.035, turn=rot("y", r.uniform(-2.5, 2.5)), material="stone", smooth=50)
            x += w
        y += tall
    return m


def fence_iron():
    m = Prop("Fence", "kit")
    m.look("iron", "#25272A", layer("#5C4030", "clamp(noise(12, 2)*0.8 - 0.3, 0, 0.6)"))
    stones(m)
    m.box((3.0, 0.30, 0.34), "stone", (0, 0.15, 0), 0.02, material="stone")
    for y in (0.48, 1.62):
        m.box((3.0, 0.045, 0.045), "iron", (0, y, 0), material="gunmetal")
    for k in range(20):
        x = -1.425 + k * 0.15
        m.rod((x, 0.28, 0), (x, 1.80, 0), 0.013, "iron", 5, material="gunmetal")
        m.rod((x, 1.80, 0), (x, 1.95, 0), 0.028, "iron", 5, r2=0.001, material="gunmetal")
    for x in (-1.47, 1.47):
        m.box((0.07, 1.75, 0.07), "iron", (x, 1.15, 0), 0.006, material="gunmetal")
    return m


def gate_farm():
    m = Prop("Gate", "kit")
    woods(m, "#80694E", "#A3917A")
    for s in (-1, 1):
        m.box((0.22, 1.75, 0.22), "dark", (s * 1.95, 0.80, 0), 0.02, material="wood")
    for y in (0.28, 0.52, 0.78, 1.04, 1.28):
        m.box((3.60, 0.11, 0.045), "wood", (0, y, 0), 0.008, material="wood")
    for x in (-1.75, 0, 1.75):
        m.box((0.12, 1.16, 0.05), "wood", (x, 0.78, 0.045), 0.008, material="wood")
    for s in (-1, 1):
        m.box((2.0, 0.10, 0.04), "wood", (s * 0.88, 0.78, 0.045), 0.006, turn=rot("z", -s * 27), material="wood")
    for y in (0.40, 1.15):
        m.box((0.42, 0.05, 0.02), "iron", (-1.72, y, 0.08), material="gunmetal")
    return m


ALL = [bridge_wood, bridge_stone, pier, fence_wood, fence_picket, wall_stone, fence_iron, gate_farm]


def main(everything):
    OUT.mkdir(parents=True, exist_ok=True)
    wanted = sys.argv[2:]
    for make in (m for m in everything if not wanted or m.__name__ in wanted):
        make().save(make.__name__)
        if len(sys.argv) > 1:
            subprocess.run([sys.argv[1], "sculpt", str(ROOT / "target" / "studio-models" / f"{make.__name__}.json"), "--out", str(OUT), "--name", make.__name__], check=True)
            (OUT / f"{make.__name__}.txt").unlink()  # nothing in it moves


if __name__ == "__main__":
    main(ALL)
