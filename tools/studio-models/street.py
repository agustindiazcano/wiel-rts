"""Benches, signs, posts and rubbish for the map editor, each one a single mesh. Use it like props.py:

    python street.py SCULPTOR [NAME..]
"""
import math
import random

from props import Prop, main, woods
from studio import ball, layer, relief, rot, shift


def turned(m, profile, a, b, look, sides, **kw):
    """Lathe with pairs of radius and meters from `a` toward `b`."""
    d = math.dist(a, b)
    m.lathe([(t / d, r) for r, t in profile], a, b, look, sides, **kw)


def metal(m, name, color, rust=0.5):
    m.look(name, color, layer("#6B4630", f"clamp(noise(5, 2)*0.9 - 0.15, 0, {rust})"), layer("#3A352E", "clamp(0.25 - y*0.8, 0, 0.5)"), layer(tone="1 + noise(18, 2)*0.12"))


def bench():
    """1.7 m, the back at -z."""
    m = Prop("Bench", "kit")
    woods(m, "#7D5A3A", "#A08360")
    metal(m, "black", "#26282A", 0.3)
    for k in range(4):
        m.box((1.7, 0.035, 0.095), "wood", (0, 0.45, 0.20 - k * 0.115), 0.008, material="wood")
    for k in range(3):
        m.box((1.7, 0.095, 0.032), "wood", (0, 0.58 + k * 0.125, -0.235 - k * 0.028), 0.008, turn=rot("x", -13), material="wood")
    for s in (-1, 1):
        x = s * 0.70
        for a, b in (((x, 0, 0.26), (x, 0.43, 0.20)), ((x, 0, -0.30), (x, 0.43, -0.20)), ((x, 0.43, -0.20), (x, 0.90, -0.32)), ((x, 0.425, 0.22), (x, 0.425, -0.20)), ((x, 0.43, 0.20), (x, 0.65, 0.20)), ((x, 0.65, 0.22), (x, 0.65, -0.26))):
            m.rod(a, b, 0.022, "black", 6, material="gunmetal")
    return m


def signpost():
    """Two boards that point to both sides, 2.4 m."""
    m = Prop("Sign", "kit")
    woods(m, "#80694E", "#A3917A")
    m.box((0.13, 2.7, 0.13), "dark", (0, 1.05, 0), 0.012, turn=rot("z", 1.5), material="wood")
    for y, s, words in ((1.98, 1, "RIVER 2"), (1.60, -1, "TOWN 5")):
        tip, end = s * 0.86, -s * 0.34
        outline = [(end, y - 0.14), (tip - s * 0.15, y - 0.14), (tip, y), (tip - s * 0.15, y + 0.14), (end, y + 0.14)]
        m.prism(outline if s > 0 else outline[::-1], "front", 0.065, 0.105, "wood", material="wood")
        m.text(words, 0.13, "#2B2119", (s * 0.22, y - 0.045), m=shift(0, 0, 0.107), material="paint")
    return m


def danger_sign():
    """Minefield, 1.5 m."""
    m = Prop("Sign", "kit")
    woods(m, "#80694E", "#A3917A")
    metal(m, "red", "#A3231C", 0.45)
    m.box((0.07, 1.9, 0.07), "dark", (0, 0.60, 0), 0.008, turn=rot("z", -4), material="wood")
    m.box((0.78, 0.50, 0.025), "red", (0, 1.22, 0.05), 0.008, turn=rot("z", -4), material="paint")
    m.text("DANGER", 0.135, "#ECE7DA", (0, 1.30), m=shift(0, 0, 0.065), material="paint")
    m.text("MINES", 0.165, "#ECE7DA", (0, 1.08), m=shift(0, 0, 0.065), material="paint")
    return m


def lantern():
    """Iron post of an old square, 3.6 m. The glass gives light."""
    m = Prop("Lantern", "kit")
    metal(m, "iron", "#23292A", 0.25)
    turned(m, [(0.0, -0.3), (0.19, -0.3), (0.19, 0.14), (0.13, 0.20), (0.13, 0.55), (0.07, 0.68), (0.05, 1.0), (0.045, 2.75), (0.08, 2.80), (0.08, 2.86), (0.03, 2.92), (0.0, 2.92)], (0, 0, 0), (0, 1, 0), "iron", 10, material="gunmetal")
    m.rod((-0.30, 2.62, 0), (0.30, 2.62, 0), 0.016, "iron", 6, material="gunmetal")
    m.box((0.22, 0.38, 0.22), "#FFD79A", (0, 3.12, 0), 0.01, material="resin.glow")
    for x in (-0.125, 0.125):
        for z in (-0.125, 0.125):
            m.rod((x, 2.90, z), (x, 3.34, z), 0.013, "iron", 5, material="gunmetal")
    turned(m, [(0.0, 3.33), (0.23, 3.33), (0.21, 3.38), (0.08, 3.52), (0.03, 3.56), (0.03, 3.62), (0.0, 3.66)], (0, 0, 0), (0, 1, 0), "iron", 8, material="gunmetal")
    return m


def power_pole():
    """Wooden pole for wires, 8 m, with its cross along x."""
    m = Prop("Pole", "kit")
    woods(m, "#5F4E3C", "#82705A")
    metal(m, "iron", "#4A4D50", 0.5)
    m.rod((0, -0.8, 0), (0.05, 8.2, 0), 0.155, "dark", 9, r2=0.105, material="wood")
    for y, half in ((7.55, 1.15), (6.85, 0.90)):
        m.box((half * 2, 0.12, 0.10), "dark", (0.05, y, 0.12), 0.01, material="wood")
        for s in (-1, 1):
            m.rod((0.05 + s * 0.55, y - 0.03, 0.12), (0.05, y - 0.50, 0.11), 0.016, "iron", 5, material="gunmetal")
            for far in (0.92, 0.48):
                turned(m, [(0.0, 0.0), (0.035, 0.0), (0.055, 0.03), (0.03, 0.06), (0.05, 0.09), (0.02, 0.14), (0.0, 0.14)], (0.05 + s * half * far, y + 0.06, 0.12), (0.05 + s * half * far, y + 1.06, 0.12), "#6F8F86", 7, material="plain.gloss")
    turned(m, [(0.0, 0.0), (0.20, 0.0), (0.20, 0.62), (0.16, 0.68), (0.0, 0.68)], (0.08, 5.55, 0.32), (0.08, 6.55, 0.32), "iron", 10, material="gunmetal")
    return m


def trash_can():
    """Dented drum with bags beside it."""
    m, r = Prop("Bin", "kit"), random.Random(2)
    metal(m, "zinc", "#8C9294", 0.55)
    m.look("bag", "#17181B", layer(tone="1 + noise(9, 2)*0.35"))
    rings = [(0.0, 0.02), (0.25, 0.02)]
    for k in range(6):
        y = 0.06 + k * 0.13
        rings += [(0.265 + k * 0.006, y), (0.282 + k * 0.006, y + 0.055)]
    turned(m, rings + [(0.315, 0.84), (0.30, 0.86), (0.0, 0.80)], (0, 0, 0), (0, 1, 0), "zinc", 14, material="gunmetal")
    turned(m, [(0.33, 0.0), (0.33, 0.04), (0.20, 0.10), (0.04, 0.12), (0.04, 0.16), (0.0, 0.16)], (0.05, 0.85, 0), (0.15, 1.84, 0.06), "zinc", 14, material="gunmetal")
    for x, z, s in ((0.62, 0.12, 0.33), (0.34, 0.55, 0.27), (-0.48, 0.38, 0.24)):
        m.solid(relief(ball((x, s * 0.72, z), (s, s * 0.86, s * 0.92)), "0.035*noise(6, 2) + 0.02*noise(14, 2)"), "bag", 0.03, faces=260, error=0.03, material="plain.gloss", smooth=50)
        m.rod((x, s * 1.45, z), (x + 0.03, s * 1.85, z), 0.05, "bag", 6, r2=0.075, material="plain.gloss")
    return m


def dumpster():
    """1.9 m, as high as the chest: cover."""
    m = Prop("Dumpster", "kit")
    metal(m, "green", "#2F4F3E", 0.6)
    metal(m, "lid", "#1E2220", 0.2)
    side = [(-0.55, 0.16), (0.50, 0.16), (0.62, 1.12), (-0.55, 1.30)]
    m.prism(side, "side", -0.95, 0.95, "green", material="paint")
    for x in (-0.95, -0.48, 0, 0.48, 0.95):
        m.box((0.06, 0.86, 0.05), "green", (x * 0.97, 0.66, 0.60), 0.006, turn=rot("x", 7), material="paint")
    for x in (-0.48, 0.48):
        m.box((0.93, 0.045, 1.24), "lid", (x, 1.245, 0.03), 0.01, turn=rot("x", 8.7), material="plain.gloss")
    for s in (-1, 1):
        m.box((0.07, 0.09, 0.80), "lid", (s * 0.98, 0.86, 0), 0.01, material="gunmetal")
        for z in (-0.40, 0.36):
            m.rod((s * 0.80 - 0.03, 0.08, z), (s * 0.80 + 0.03, 0.08, z), 0.08, "lid", 10, material="plain.rubber")
    return m


def tires():
    """Old tires in a pile, 0.9 m."""
    m = Prop("Tires", "kit")
    m.look("tire", "#1D1E20", layer("#6A6152", "clamp(noise(3, 2)*0.8 + (ny - 0.6)*0.5, 0, 0.45)"), layer(tone="1 + noise(22, 2)*0.2"))
    ring = [(0.19, -0.075), (0.21, -0.10), (0.31, -0.10), (0.345, -0.06), (0.345, 0.06), (0.31, 0.10), (0.21, 0.10), (0.19, 0.075), (0.23, 0.0), (0.19, -0.075)]

    def tire(x, y, z, lean=0, turn=0):
        a, b = math.radians(lean), math.radians(turn)
        axis = (math.sin(a) * math.sin(b), math.cos(a), math.sin(a) * math.cos(b))
        turned(m, ring, (x, y, z), tuple(p + q for p, q in zip((x, y, z), axis)), "tire", 14, material="plain.rubber")

    for k, (x, z) in enumerate([(0, 0), (0.04, 0.02), (-0.03, 0.05), (0.02, -0.03)]):
        tire(x, 0.10 + k * 0.20, z, 2 * (k % 2), 90 * k)
    tire(0.70, 0.10, 0.18)
    tire(0.66, 0.30, 0.12, 5, 40)
    tire(0.20, 0.31, 0.56, 72, 10)
    return m


if __name__ == "__main__":
    main([bench, signpost, danger_sign, lantern, power_pole, trash_can, dumpster, tires])
