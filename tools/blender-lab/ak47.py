"""AK-47 (type II, milled receiver), measured on a photograph of 1280 pixels where it is 0.87 m long.

Muzzle at +Z; the origin is over the grip, at the height of the barrel."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from lab import *

out = start()
MM = 0.87 / (1226 - 52)
Q = lambda *pts: [((800 - x) * MM, (157 - y) * MM) for x, y in pts]  # pixels to (z, y)
P = lambda x, y, side=0.0: ((side), (157 - y) * MM, (800 - x) * MM)
R = lambda px: px * MM

STEEL, DARK, WORN = srgb(0x3A3E44), srgb(0x1C1E21), srgb(0x9CA2A8)


def steel(p, n):
    k = noise(p, 60) * 0.5 + noise(p, 260, 2) * 0.35
    return mix(mix(STEEL, DARK, 0.5 - k), WORN, max(0.0, k - 0.38) * 1.3)


def wood(p, n):
    ring = math.sin(p.y * 620 + p.x * 240 + noise((p.x * 3, p.y * 3, p.z * 0.35), 30) * 7)
    streak = noise((p.x * 9, p.y * 9, p.z * 0.5), 60)
    c = mix(srgb(0x4E2411), srgb(0x7A4326), 0.5 + 0.30 * ring + 0.6 * streak)
    return mix(c, srgb(0x2A110A), max(0.0, noise(p, 30) - 0.1) * 1.2)


def mag_steel(p, n):
    k = noise(p, 45)
    return mix(srgb(0x33302F), srgb(0x6B4A3A), max(0.0, k) * 0.8)


pieces = []
add = lambda bm, paint=steel, mat="gunmetal", smooth=35: pieces.append(Piece(bm, paint=paint, mat=mat, smooth=smooth))

# Barrel, muzzle nut and cleaning rod
add(lathe([(0, R(8)), (R(8), R(10)), (R(20), R(10)), (R(21), R(8.5)), (R(120), R(8.5)), (R(121), R(10)), (R(300), R(11)), (R(480), R(13))], P(54, 157), P(534, 157), 24))
add(rod(P(53, 157), P(58, 157), R(5.2), 16), lambda p, n: (0.004, 0.004, 0.004))
add(rod(P(74, 178), P(330, 178), R(2.6), 10))
add(rod(P(72, 178), P(80, 178), R(4), 10))

# Front sight: a block with a window, ears and the post
front = slab(Q((66, 143), (110, 143), (110, 170), (100, 180), (76, 180), (66, 172)), R(12), 0.0012)
add(front)
tower = slab(Q((70, 146), (106, 146), (104, 128), (97, 100), (73, 100), (71, 120)), R(7), 0.0)
tower = boolean(tower, slab(Q((80, 141), (99, 141), (96, 126), (80, 126)), R(20)))
add(bevel(tower, 0.0008))
ears = slab(Q((70, 104), (97, 104), (97, 96), (90, 90), (74, 91), (70, 97)), R(12), 0.0)
ears = boolean(ears, rod(P(60, 92), P(110, 92), R(8), 20))
add(bevel(ears, 0.0006))
add(rod(P(86, 104), P(86, 89), R(1.8), 8))

# Gas block and gas tube, with its vents
gas = slab(Q((190, 146), (206, 146), (222, 117), (232, 113), (268, 113), (268, 138), (246, 141), (240, 146), (240, 171), (190, 171)), R(12), 0.0014)
add(gas)
tubes = rod(P(262, 125), P(345, 125), R(11.5), 24)
for k in range(5):
    tubes = boolean(tubes, box((R(40), R(4), R(5)), P(280 + k * 9, 122), 0))
add(tubes)
add(rod(P(262, 125), P(345, 125), R(8), 16), lambda p, n: (0.006, 0.006, 0.006))
add(slab(Q((210, 170), (236, 170), (232, 179), (214, 179)), R(5), 0.0008))

# Hand guards
upper = lathe([(0, R(17)), (R(3), R(19.5)), (R(140), R(20.5)), (R(146), R(19))], P(340, 121), P(486, 121), 28)
upper = boolean(upper, box((0.2, R(40), 0.4), P(413, 162)))
add(dice(dice(upper, 0.0045, "y"), 0.012, "z"), wood, "wood.gloss")
add(lathe([(0, R(20)), (R(5), R(20))], P(484, 121), P(489, 121), 28))
lower = slab(Q((340, 145), (372, 143), (380, 147), (425, 147), (432, 143), (546, 148), (546, 192), (536, 203), (522, 202), (345, 184)), R(23), 0.0085, 4)
add(dice(dice(lower, 0.0045, "y"), 0.012, "z"), wood, "wood.gloss")
add(slab(Q((318, 141), (340, 139), (340, 187), (333, 186), (318, 176)), R(21), 0.004, 3))
add(rod(P(329, 122), P(341, 122), R(20), 24))

# Rear sight
add(slab(Q((487, 107), (504, 107), (508, 103), (560, 103), (576, 109), (576, 142), (548, 148), (487, 144)), R(17), 0.0016))
add(slab(Q((499, 99), (560, 97), (584, 95), (584, 101), (560, 104), (499, 104)), R(8), 0.0005))
add(box((R(24), R(7), R(9)), P(564, 100), 0.0008))
add(slab(Q((579, 103), (584, 103), (584, 92), (579, 92)), R(8), 0.0003))

# Receiver, with its shallow cut on both sides
receiver = slab(Q((547, 134), (576, 136), (640, 158), (893, 158), (899, 166), (900, 186), (888, 212), (700, 210), (560, 198), (547, 194)), R(21), 0.0)
for s in (-1, 1):
    receiver = boolean(receiver, slab(Q((556, 171), (661, 171), (663, 174), (663, 191), (661, 194), (556, 194)), R(3), 0, x=s * R(21)))
add(bevel(receiver, 0.0011))
add(slab(Q((640, 153), (893, 153), (893, 160), (640, 160)), R(22.5), 0.0007))
# Dust cover: rounded top with ribs
cover = slab(Q((576, 111), (858, 111), (872, 118), (892, 142), (894, 156), (640, 156), (576, 137)), R(20), 0.0075, 4)
add(cover)
for x in (600, 836):
    add(slab(Q((x, 108.5), (x + 9, 108.5), (x + 9, 135), (x, 135)), R(20.8), 0.004, 3))
add(slab(Q((612, 116), (832, 116), (832, 121), (612, 121)), R(21), 0.0012))
add(slab(Q((612, 128), (840, 128), (840, 132), (612, 132)), R(21), 0.0012))
add(box((R(9), R(9), R(8)), P(893, 141), 0.001))
# Rivets
for x, y, r in ((710, 194, 6), (730, 190, 6), (783, 200, 6), (815, 173, 4.5), (893, 175, 3)):
    add(lathe([(0, R(r)), (R(44), R(r))], P(x, y, -R(22)), P(x, y, R(22)), 14), lambda p, n: mix(WORN, STEEL, 0.4 + noise(p, 200)))
# Right side: bolt, its handle and the selector
add(box((R(4), R(13), R(120)), P(690, 146, -R(20.5)), 0.0006), lambda p, n: mix(srgb(0xB4B8BC), STEEL, 0.4 + 0.5 * noise(p, 120)))
add(rod(P(655, 148, -R(20)), P(655, 146, -R(50)), R(5), 14, R(6.5)))
add(slab(Q((690, 158), (700, 152), (800, 166), (822, 162), (822, 184), (800, 180), (700, 164)), R(2), 0.0006, x=-R(23.5)))

# Magazine: the section follows an arc, with ribs
def arc(k):
    """Center, tilt and depth of the magazine at `k` of its length."""
    a = np.array([[656, 196], [650, 240], [625, 300], [582, 356], [528, 398]], float)
    t = k * 4
    i = min(int(t), 3)
    f = t - i
    p = [a[max(i - 1, 0)], a[i], a[i + 1], a[min(i + 2, 4)]]
    c = 0.5 * (2 * p[1] + (p[2] - p[0]) * f + (2 * p[0] - 5 * p[1] + 4 * p[2] - p[3]) * f * f + (3 * p[1] - p[0] - 3 * p[2] + p[3]) * f**3)
    return c, math.radians(2 + 48 * k**1.25)


def sweep(front_, back, half, k0, k1, steps, round_=0.0):
    bm = bmesh.new()
    rings = []
    for s in range(steps + 1):
        c, tilt = arc(k0 + (k1 - k0) * s / steps)
        across = np.array([math.cos(tilt), math.sin(tilt)])
        ring = []
        for u, side in ((front_, -1), (back, -1), (back, 1), (front_, 1)):
            x, y = c + across * u
            ring.append(bm.verts.new(P(x, y, side * R(half))))
        rings.append(ring)
    for a, b in zip(rings, rings[1:]):
        for k in range(4):
            bm.faces.new((a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]))
    bm.faces.new(rings[0][::-1])
    bm.faces.new(rings[-1])
    outward(bm)
    return bevel(bm, round_, 2, 40) if round_ else bm


add(sweep(-41, 39, 16, 0, 1, 18, 0.0022), mag_steel)
for u in (-22, -6, 10, 25):
    add(sweep(u - 3.2, u + 3.2, 18, 0.12, 0.84, 16, 0.0009), mag_steel)
add(sweep(-43, -36, 11, 0.05, 1.0, 16, 0.001), mag_steel)
add(sweep(-44, 42, 18.5, 0.95, 1.025, 2, 0.0012), mag_steel)
add(sweep(-34, 32, 17.6, 0.885, 0.91, 1, 0.0006), mag_steel)

# Trigger group
guard = [P(706, 212), P(707, 240), P(716, 247), P(735, 250), P(785, 251), P(797, 247), P(806, 226)]
add(tube(guard, R(6.5), 8, 0.36))
add(slab(Q((705, 209), (731, 209), (731, 240), (724, 242), (718, 256), (713, 254), (714, 241), (705, 240)), R(8), 0.0008))
add(tube([P(785, 206), P(787, 218), P(783, 230), P(775, 239), P(766, 241)], R(4), 8))

# Grip and stock
grip = slab(Q((805, 216), (882, 214), (879, 238), (884, 262), (903, 318), (900, 336), (884, 346), (858, 349), (849, 341), (845, 316), (834, 286), (812, 246), (803, 238)), R(17), 0.0105, 5)
add(dice(dice(grip, 0.0045, "y"), 0.012, "z"), wood, "wood.gloss")
add(slab(Q((803, 211), (884, 210), (882, 219), (806, 221)), R(18), 0.0015))
stock = slab(Q((922, 160), (1000, 173), (1012, 173), (1026, 166), (1040, 165), (1219, 196), (1202, 337), (1188, 338), (1130, 310), (922, 219)), R(19), 0.009, 5)
add(dice(dice(stock, 0.0045, "y"), 0.012, "z"), wood, "wood.gloss")
add(slab(Q((1217, 195), (1226, 199), (1225, 214), (1209, 334), (1200, 341), (1198, 337)), R(19), 0.0016))
add(slab(Q((898, 156), (926, 161), (919, 217), (888, 214)), R(18), 0.0022, 3))
# Sling loop on the left side
add(box((R(4), R(18), R(26)), P(985, 203, R(20)), 0.001))
add(tube([P(975, 182, R(23)), P(958, 180, R(24)), P(946, 216, R(24)), P(952, 226, R(24)), P(964, 220, R(24)), P(977, 190, R(23))], R(3), 8))
add(rod(P(990, 204, R(19)), P(990, 204, R(24)), R(5), 12), lambda p, n: WORN)

for p in pieces:
    p.node = "LabRifle"
write(out / "ak47.glb", pieces, reach=0.04, dark=0.25)
