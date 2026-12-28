"""Marine in woodland digital camouflage: plate carrier, high cut helmet with its headset, gloves and knee
pads. After photographs of the equipment; the patches are inventions."""

from person import *

m = Model("StudioMarine", "person", shoulder=list(SHOULDER), neck=list(NECK), size=2048)
COYOTE, WEB, STRAP, BLACK, FOLIAGE = "#6A563E", "#75614A", "#5C4B37", "#1A1B1D", "#3E4234"

# --- Jacket, with its sleeves down
trunk = join(ball((0, 1.33, -0.012), (0.176, 0.225, 0.126)), ball((0, 1.08, 0.0), (0.166, 0.21, 0.124)), brick((0, 0.900, 0.0), (0.188, 0.18, 0.138), 0.10), both(limb((0.04, 1.500, -0.020), (SHOULDER[0], Y - 0.006, Z), 0.052, 0.070)), k=0.07)
sleeve = both(join(limb((0.17, Y - 0.010, Z), (0.48, Y - 0.004, Z), 0.071, 0.060), limb((0.48, Y - 0.004, Z), (0.755, Y, Z), 0.060, 0.046), k=0.03))
lo, hi = (-0.84, 0.76, -0.24), (0.84, 1.69, 0.24)
garment = m.field("jacket", cached(meet(join(trunk, sleeve, k=0.05), f("0.855 - y"), f("abs(x) - 0.752")), 0.011, lo, hi))
under = m.field("under", cached(join(ball((0, 1.33, -0.012), (0.150, 0.20, 0.104)), ball((0, 1.08, 0.0), (0.140, 0.20, 0.104)), brick((0, 0.900, 0.0), (0.162, 0.16, 0.112), 0.09),
    both(limb((0.04, 1.490, -0.020), (SHOULDER[0], Y - 0.004, Z), 0.040, 0.052)), both(limb((0.17, Y, Z), (0.48, Y, Z), 0.052, 0.042)), both(limb((0.48, Y, Z), (0.80, Y, Z), 0.042, 0.029)), k=0.05), 0.011, lo, hi))
ARM = f"{AX} ang = atan2(z - ({Z:.5f}), y - {Y:.5f})*0.066; u = (ax - 0.305)/0.033; v = (ang - 0.060)/0.022; pt = (abs(u) < 1)*(abs(v) < 1)*(y > 1.3); rk = (abs(ax - 0.362) < 0.016)*(abs(ang - 0.060) < 0.020)*(y > 1.3);"
m.look("camo", GREEN, *WOODLAND, layer(tone=GRAIN), dust(0.6), lets=CAMO, rough=0.90)
m.look("jacket", GREEN, *WOODLAND, layer(tone=GRAIN),
    layer("#7D3A34", "pt*(x < 0)"), layer("#A8A392", "pt*(x < 0)*(fract((v + 1)*1.75) < 0.5)"),
    layer("#2C364E", "pt*(x < 0)*(u > 0.1)*(v < 0.08)"), layer("#A8A392", "pt*(x < 0)*(u > 0.1)*(v < 0.08)*(hypot(fract(u*9) - 0.5, fract(v*7) - 0.5) < 0.26)"),
    layer("#33382A", "pt*(x > 0)"), layer("#8C8A6E", "pt*(x > 0)*(star(u*0.9, v*0.75, 0.62) | (abs(hypot(u, v*0.75) - 0.72) < 0.05))"),
    layer("#33382A", "rk"), layer("#14150F", "rk*(every(ang - 0.050 + abs(ax - 0.362)*0.8, 0.0100) < 0.0026)"),
    layer(tone="1 - 0.55*line(x, 0.0016)*(z > 0) - 0.40*line(ax - 0.722, 0.0013)*(y > 1.3) - 0.35*line(ax - 0.215 - (y - 1.45)*0.2, 0.0012)*(y > 1.3)"),
    dust(0.6), lets=CAMO + ARM, rough=0.90)
cloth(m, garment, under, "jacket", 3800, "jacket",
    pin="max(max(step(0.730, 0.748, ax), step(1.525, 1.545, y)), 0.25*step(0 - 0.885, 0 - 0.865, 0 - y))",
    open_="(ax > 0.7495) | (y < 0.8575) | ((y > 1.535) & (ax < 0.075))",
    slack=["if(ax > 0.21, 0.16, 0.03)", "if(ax > 0.21, 0.03, 0.10)", "0.03"], lets=AX,
    relief_=f"{ARM} {WEAVE} + pt*0.0012 + rk*0.0012 - line(x, 0.0016)*(z > 0)*0.0016 - line(ax - 0.722, 0.0012)*0.0009 + (ax > 0.722)*0.0008")
throat = limb((0, 1.500, -0.020), (0, 1.590, -0.018), 0.086, 0.070)
collar = carve(meet(shell(throat, 0.007), f("y - 1.590 + z*0.35"), f("1.505 - y")), limb((0, 1.50, 0.060), (0, 1.66, 0.100), 0.012, 0.050))
m.solid(collar, "camo", 0.0040, faces=320, error=0.02, reach=1.8, rig="body", layer=0, relief=WEAVE)
m.solid(meet(shell(grow(throat, -0.006), 0.010), f("y - 1.562 + z*0.4"), f("1.47 - y")), plain(m, "#4B4636", 0.9), 0.005, faces=140, error=0.02, reach=1.8, rig="body", layer=0)

# --- Trousers
IN = inside(LEG)


def leg(k, pocket):
    s = join(limb((0, -0.02, -0.004), (0, -0.42, 0.004), 0.090 + k, 0.070 + k), limb((0, -0.42, 0.002), (0, -0.735, -0.020), 0.070 + k, 0.062 + k), ball((0, -0.05, -0.040), (0.080 + k, 0.11, 0.070 + k)), k=0.05)
    if pocket:
        s = join(s, brick((0.090, -0.250, 0.002), (0.014, 0.088, 0.074), 0.010), k=0.014)
    return moved(meet(s, f("0 - 0.725 - y")), LEG)


hips = lambda k: join(ball((0, 0.930, 0.0), (0.150 + k, 0.105, 0.100 + k)), both(ball((0.07, 0.880, -0.036), (0.076 + k, 0.085, 0.064 + k))), k=0.06)
lo, hi = (-0.36, 0.10, -0.26), (0.36, 1.12, 0.25)
pants = m.field("pants", cached(join(hips(0.006), both(leg(0.006, True)), k=0.045), 0.011, lo, hi))
m.look("pants", GREEN, *WOODLAND, layer(tone=GRAIN),
    layer(tone="1 - 0.35*line(qz + 0.004, 0.0011)*(qx > 0)*(fract(qy/0.0045) < 0.62)"),
    layer(tone="1 - 0.45*line(qy + 0.182, 0.0014)*(qx > 0.07)*(abs(qz) < 0.074)"),
    layer("#24241C", "(hypot(qy + 0.194, abs(qz) - 0.050) < 0.0065)*(qx > 0.085)"), dust(1.0), lets=CAMO + IN, rough=0.90)
cloth(m, pants, m.field("legs", cached(join(hips(-0.012), both(leg(-0.014, False)), k=0.03), 0.011, lo, hi)), "pants", 3200, "legs",
    pin="max(step(0.955, 0.975, y), step(0 - 0.215, 0 - 0.200, 0 - y))", open_="(y > 1.0) | (qy < 0 - 0.722)", slack=["0.03", "0.13", "0.03"], lets=IN)

# --- Knee pads
near = moved(leg(0.006, False)["of"], LEG)
shin_ = inside(LOWER, "sx sy sz", "x")
for y0 in (0.055, -0.075):
    m.solid(meet(carve(grow(near, 0.0095), grow(near, -0.002)), f(f"{shin_} abs(sy - ({y0})) - 0.014")), plain(m, STRAP, dirt=0.6), 0.0055, faces=190, error=0.02, reach=1.2, mirror=True, rig="legs")
pad = join(meet(join(ball((0, -0.008, 0.050), (0.064, 0.094, 0.054)), brick((0, -0.008, 0.070), (0.046, 0.068, 0.024), 0.018), k=0.012), f("0.035 - z")), brick((0, 0.022, 0.092), (0.030, 0.010, 0.006), 0.005), brick((0, -0.034, 0.092), (0.030, 0.010, 0.006), 0.005), k=0.004)
m.look("pad", "#34362C", layer("#4F4C3A", "hypot(lx/0.052, (ly + 0.008)/0.080) > 0.93", rough=0.85), layer(tone="1 + noise(420, 1)*0.05"), layer("#8A8064", "clamp(noise_at(lx, ly*6, lz, 30, 2) - 0.28, 0, 1)*0.5"), layer("#77797A", "hypot(abs(lx) - 0.036, abs(ly + 0.008) - 0.052) < 0.0055"), dust(0.7), rough=0.50)
m.solid(pad, "pad", 0.0046, LOWER, mirror=True, faces=240, error=0.02, reach=0.3, rig="shin", relief="0 - line(hypot(lx/0.045, (ly + 0.008)/0.070)*0.05 - 0.046, 0.0012)*0.0012")
boots(m, "#6E5B44", "#5A4C3A", "#352C22", "#40342A")


# --- Head: a darker man, with a longer jaw
def face(v):
    v = v.copy()
    low = np.clip((-0.045 - v[:, 1]) / 0.05, 0, 1) * np.clip((v[:, 2] + 0.09) / 0.05, 0, 1)
    v[:, 0] *= 1 + 0.030 * low
    v[:, 1] -= 0.0035 * low
    nose = np.exp(-((v[:, 0] / 0.016) ** 2) - ((v[:, 1] + 0.034) / 0.014) ** 2) * (v[:, 2] > 0)
    v[:, 0] *= 1 + 0.10 * nose
    v[:, 2] -= 0.0012 * nose
    return v


skull = head(m, "marine", "#8C6650", "#7C4F42", "#17100C", "#17120F", "#3A2414", face, stubble=0.80, faces=3600)

# --- Helmet, cut high over the ears, with rails, mount, headset and lamp
m.curve("rim", (-0.17, 0.088), (-0.085, 0.092), (-0.060, 0.128), (-0.035, 0.156), (0.040, 0.158), (0.075, 0.160), (0.105, 0.171), (0.14, 0.175))
crown = join(ball((0, 0.169, -0.012), (0.1180, 0.121, 0.140)), ball((0, 0.150, -0.030), (0.120, 0.100, 0.127)), k=0.03)
cover = relief(crown, "(0.5 - abs(noise(14, 2)))*0.0036")
helmet = carve(meet(cover, f("rim(z) - y", True)), grow(crown, -0.013))
SEAM = "sm = max(line(abs(lx) - 0.058, 0.0013), line(lz + 0.02, 0.0013)*(abs(lx) > 0.058))*(ly > 0.206); bd = abs(ly - 0.196 - lz*0.05) < 0.0085; tu = atan2(lx, lz)*0.13;"
m.look("helmet", GREEN, *WOODLAND, layer(tone=GRAIN), layer("#4B4A38", "bd"), layer(tone="0.5", mask="bd*(every(tu, 0.030) < 0.0008)"),
    layer("#8C8A6E", "bd*(abs(tu) < 0)"), layer("#2C2A22", "(ly < rim(lz) + 0.006)"), layer("#1D1C19", "ins < 0 - 0.006"), layer(tone="1 - 0.40*sm"),
    lets=CAMO + SEAM + "ins = (hypot(hypot(lx/0.118, (ly - 0.169)/0.121), (lz + 0.012)/0.140) - 1)*0.11;", rough=0.90)
m.solid(helmet, "helmet", 0.0050, HEAD, faces=1500, error=0.02, reach=0.5, rig="head", relief=f"{SEAM} {WEAVE} + bd*0.0022 - sm*0.0014")
on_crown = lambda region, a, b: meet(carve(grow(crown, a), grow(crown, b)), region)
hard = plain(m, "#2A2B28", 0.45, 0.5)
rail = slab(soft([(-0.075, 0.150), (-0.045, 0.176), (0.050, 0.180), (0.066, 0.172), (0.060, 0.164), (0.040, 0.166), (-0.038, 0.162), (-0.066, 0.140)], 0.006), "side", 0.02, 0.2)
m.solid(on_crown(rail, 0.0085, -0.002), hard, 0.0046, HEAD, mirror=True, faces=210, error=0.02, reach=0.4, rig="head")
m.look("mount", "#26272A", layer("#050505", "hypot(lx, ly - 0.224) < 0.0055"), layer("#050505", "(abs(abs(lx) - 0.011) < 0.0012)*(ly < 0.215)"), rough=0.42)
m.solid(join(on_crown(slab(soft(rect(-0.019, 0.188, 0.019, 0.250), 0.008), "front", 0, 0.3), 0.009, -0.002), brick((0, 0.202, 0.124), (0.024, 0.009, 0.010), 0.003), brick((0, 0.186, 0.130), (0.021, 0.012, 0.008), 0.003)), "mount", 0.0042, HEAD, faces=260, error=0.02, reach=0.4, rig="head")
lamp = mul(HEAD, shift(0.121, 0.186, 0.020))
m.lathe([(0, 0), (0, 0.0075), (0.62, 0.0075), (0.68, 0.0105), (1, 0.0105), (0.97, 0.008), (0.97, 0)], (0, 0, -0.035), (0, 0, 0.030), hard, 12, matrix=flat(lamp), rig="head")
m.box((0.010, 0.018, 0.026), hard, (-0.004, -0.008, -0.008), 0.003, m=lamp, rig="head", segments=1)
cup = m.look("cup", "#4C4A3A", layer(tone="1 + noise(420, 1)*0.05"), layer("#141414", "lx < 0.082", rough=0.8), layer(tone="0.6", mask="line(hypot((ly - 0.121)/0.036, (lz + 0.016)/0.028)*0.03 - 0.022, 0.0012)*(lx > 0.09)"), rough=0.55)
m.solid(join(brick((0.092, 0.121, -0.016), (0.018, 0.038, 0.030), 0.014), brick((0.078, 0.121, -0.016), (0.008, 0.043, 0.035), 0.008)), cup, 0.0045, HEAD, mirror=True, faces=260, error=0.02, reach=0.35, rig="head")
m.tube([(0.104, 0.100, -0.004), (0.108, 0.088, 0.018), (0.090, 0.070, 0.066), (0.052, 0.061, 0.104), (0.024, 0.062, 0.112)], 0.0024, plain(m, BLACK, 0.6), 5, 3, matrix=flat(HEAD), rig="head", smooth=80)
m.solid(ball((0.020, 0.062, 0.1125), (0.011, 0.007, 0.007)), plain(m, BLACK, 0.8), 0.0030, HEAD, faces=70, error=0.02, reach=0.35, rig="head", smooth=80)
m.solid(join(limb((0.104, 0.158, -0.016), (0.119, 0.176, -0.012), 0.0045)), hard, 0.0036, HEAD, mirror=True, faces=60, error=0.02, reach=0.35, rig="head")
# Chin strap: bands of the skin itself, a little out
side_ = lambda pts, w: slab(strip([(z + EYES[2], y + EYES[1]) for z, y in pts], w), "side", -0.2, 0.2)
bands = join(side_([(-0.080, -0.030), (-0.056, -0.054), (-0.030, -0.082), (-0.004, -0.106), (0.020, -0.1165), (0.050, -0.119)], 0.015), side_([(-0.150, -0.030), (-0.100, -0.040), (-0.060, -0.052)], 0.013))
m.look("strap", "#2E2C25", layer(tone="1 + noise(420, 1)*0.08 + 0.5*(every(y + z*0.6, 0.004) < 0.0007)"), rough=0.75)
m.solid(meet(carve(grow(skull, 0.0042), grow(skull, -0.001)), bands), "strap", 0.0036, faces=300, error=0.02, reach=2, rig="head")

# --- Gloves
glove = join(grow(hand(), 0.0022), limb((0, 0.080, 0), (0, 0, 0), 0.0375, 0.031, (1.10, 1, 0.88)), k=0.010)
KN = "kn = (abs(ly + 0.088) < 0.013)*(lz < 0 - 0.008)*(every(lx + 0.0005, 0.0205) > 0.0025); cf = abs(ly - 0.022) < 0.011;"
m.look("glove", "#5B5140", layer(tone="1 + noise(420, 1)*0.10 + noise(9, 2)*0.09"), layer("#2B2822", f"(0 - ny > 0.35)*(ly < 0)"), layer("#1D1C1A", "kn", rough=0.45), layer("#34302A", "cf"), dust(0.3), lets=KN)
m.solid(meet(glove, f("y - 0.075")), "glove", 0.0032, HAND, mirror=True, faces=1450, error=0.02, reach=0.4, rig="hand", dense=1.15, relief=f"{KN} kn*0.0022 + cf*0.0016 + {WEAVE}")

# --- Plate carrier: a thick skin over the jacket with the plates inside
core = join(ball((0, 1.33, -0.012), (0.176, 0.235, 0.126)), ball((0, 1.10, 0.0), (0.172, 0.20, 0.128)), both(limb((0.055, 1.500, -0.020), (0.14, 1.490, -0.022), 0.054, 0.052)), k=0.06)
plates = meet(join(slab(soft([(-0.135, 1.075), (0.135, 1.075), (0.135, 1.330), (0.085, 1.435), (-0.085, 1.435), (-0.135, 1.330)], 0.02), "front", -0.3, 0.3)), grow(core, 0.030), k=0.012)
shape = meet(join(grow(core, 0.015), plates, k=0.012), f("1.045 - y"))
holes = [both(limb((0.222, 1.375, -0.022), (0.222, 1.62, -0.022), 0.090, 0.098, (1, 1, 1.15))), limb((0, 1.560, -0.02), (0, 1.75, 0.0), 0.092, 0.118), limb((0, 1.480, 0.18), (0, 1.62, 0.12), 0.040, 0.092)]
vest = m.field("vest", cached(carve(carve(shape, *holes, k=0.012), grow(core, -0.012)), 0.005, (-0.26, 1.0, -0.22), (0.26, 1.62, 0.22)))
ROW = "ar = atan2(x, abs(z) + 0.05)*0.19; fl = (y > 1.060)*(y < 1.395)*!((z > 0)*(y > 1.350)); rw = fl*(fract((y - 1.060)/0.038) < 0.64); sw = line(every(ar, 0.0385), 0.0012)*rw;"
m.look("vest", COYOTE, layer(tone=GRAIN), layer(WEB, "rw"), layer(tone="1 - 0.10*rw*(every(y, 0.0028) < 0.0006) - 0.55*sw"), layer(tone="0.7", mask="line(abs(x) - 0.128, 0.0014)*(y > 1.06)*(y < 1.33)"),
    layer("#3E3527", "(z > 0)*(abs(x) < 0.085)*(abs(y - 1.392) < 0.026)", rough=0.95), layer("#8C8A6E", '(z > 0)*text("USMC", x + 0.030, y - 1.392, 0.017)'),
    layer("#B9B49A", "(z > 0)*(abs(x - 0.048) < 0.024)*(abs(y - 1.392) < 0.013)"), layer("#7D3A34", "(z > 0)*(abs(x - 0.048) < 0.024)*(abs(y - 1.392) < 0.013)*(fract((y - 1.379)/0.0075) < 0.5)"), layer("#2C364E", "(z > 0)*(abs(x - 0.036) < 0.011)*(abs(y - 1.3985) < 0.0062)"),
    dust(0.4), lets=ROW, rough=0.88)
m.solid(vest, "vest", 0.0058, faces=2200, error=0.02, reach=1.8, rig="body", relief=f"{ROW} {WEAVE}*1.5 + rw*0.0019 - sw*0.0017 + (z > 0)*(abs(x) < 0.085)*(abs(y - 1.392) < 0.026)*0.0015")
place = lambda x, y, back=False, side=False, out=0.030, **kw: stick(core, x, y, back=back, side=side, out=out, **kw)
common = dict(extra=(), tape=STRAP)

# Three pouches of magazines, with the magazines in sight
for x in (-0.082, 0.0, 0.082):
    here = place(x, 1.135)
    pouch(m, (0.076, 0.128, 0.042), here, COYOTE, flap=0.02, tape=None)
    for d in (0.013, 0.031):
        m.box((0.060, 0.060, 0.0145), plain(m, "#5E5140" if d > 0.02 else "#232426", 0.5, 0.5), (0, 0.082, d), 0.004, m=here, rig="body", segments=1)
    m.box((0.020, 0.150, 0.0035), plain(m, STRAP, 0.9), (0, 0.030, 0.0445), 0.0012, m=here, rig="body", segments=1)
pouch(m, (0.070, 0.105, 0.034), place(-0.105, 1.268, turn=0), COYOTE, flap=0.36, tape=STRAP)
pouch(m, (0.046, 0.112, 0.030), place(0.115, 1.262), COYOTE, flap=0.30, tape=STRAP)
for x, y, w, h, d in ((-1, 1.120, 0.110, 0.150, 0.045), (1, 1.120, 0.090, 0.160, 0.048)):
    pouch(m, (w, h, d), place(x, y, side=True, out=0.024), COYOTE, flap=0.4, tape=STRAP)
# Bag of water behind, with its cords, and two more pouches
pack = place(0, 1.310, back=True, out=0.028)
pouch(m, (0.215, 0.300, 0.060), pack, COYOTE, flap=0.22, faces=300)
cord = m.look("cord", "#2F2B22")
zig = [(-0.075, -0.115), (0.075, -0.075), (-0.075, -0.035), (0.075, 0.005), (-0.075, 0.045)]
m.tube([(x, y, 0.0655) for x, y in zig], 0.0022, "cord", 4, 1, matrix=flat(pack), rig="body")
m.tube([(-x, y, 0.0660) for x, y in zig], 0.0022, "cord", 4, 1, matrix=flat(pack), rig="body")
for x in (-0.110, 0.110):
    pouch(m, (0.120, 0.120, 0.062), place(x, 1.085, back=True, out=0.020), COYOTE, flap=0.46, tape=STRAP)
# Straps of the shoulders, with their pads and the drinking tube
over = lambda outline, a, b=0.0: meet(carve(grow(core, a), grow(core, b)), outline)
pads = both(slab(soft([(0.070, 1.40), (0.128, 1.40), (0.135, 1.62), (0.076, 1.62)], 0.01), "front", -0.2, 0.2))
m.look("webbing", WEB, layer(tone="1 + noise(420, 1)*0.12 - 0.35*(every(y + x*0.5, 0.0048) < 0.0009)"), rough=0.86)
m.solid(meet(over(pads, 0.030, 0.004), f("1.41 - y")), plain(m, COYOTE, 0.88), 0.0060, faces=280, error=0.02, reach=1.8, rig="body", relief="noise(30, 2)*0.0012")
m.solid(both(over(slab([(0.088, 1.36), (0.113, 1.36), (0.118, 1.62), (0.093, 1.62)], "front", -0.2, 0.2), 0.035, 0.026)), "webbing", 0.0055, faces=240, error=0.02, reach=1.8, rig="body")
for x in (0.100, -0.100):
    here = place(x, 1.405, out=0.036)
    m.box((0.042, 0.030, 0.010), plain(m, "#2B2620", 0.45, 0.5), (0, 0, 0), 0.004, m=here, rig="body", segments=1)
hose = [at(place(x, y, back=b, out=o), (0, 0, 0)) for x, y, b, o in ((-0.082, 1.46, True, 0.040), (-0.100, 1.515, True, 0.044), (-0.104, 1.515, False, 0.046), (-0.100, 1.44, False, 0.046), (-0.078, 1.34, False, 0.050), (-0.050, 1.30, False, 0.050))]
m.tube(hose, 0.0068, plain(m, "#4B4536", 0.7), 6, 2, rig="body", smooth=80)
m.rod(hose[-1], tuple(a + b for a, b in zip(hose[-1], (0.024, -0.012, 0.004))), 0.0085, plain(m, "#15161A", 0.4), 10, 0.006, rig="body")
# Radio at the left, with its antenna
radio = mul(place(0.150, 1.300, out=0.030, turn=-6), shift(0.010, 0, 0))
pouch(m, (0.066, 0.100, 0.040), radio, COYOTE, flap=0.05)
m.box((0.054, 0.070, 0.030), hard, (0, 0.062, 0.020), 0.006, m=radio, rig="body")
m.rod((0.014, 0.09, 0.020), (0.014, 0.265, 0.014), 0.0052, plain(m, BLACK, 0.6), 8, 0.0032, matrix=flat(radio), rig="body")
m.rod((-0.012, 0.09, 0.020), (-0.012, 0.108, 0.020), 0.0075, plain(m, BLACK, 0.6), 10, matrix=flat(radio), rig="body")
wire = [at(radio, (-0.012, 0.100, 0.026)), at(place(0.110, 1.45, out=0.050), (0, 0, 0)), at(place(0.098, 1.51, out=0.050), (0, 0, 0)), at(place(0.10, 1.50, back=True, out=0.050), (0, 0, 0)), at(HEAD, (0.080, 0.070, -0.070)), at(HEAD, (0.098, 0.090, -0.030))]
m.tube(wire, 0.0030, plain(m, BLACK, 0.6), 5, 2, rig="body", smooth=80)

# --- Belt, and a holster on the right thigh
waist = join(ball((0, 1.08, 0.0), (0.166, 0.21, 0.124)), brick((0, 0.900, 0.0), (0.188, 0.18, 0.138), 0.10), k=0.07)
m.solid(meet(carve(grow(waist, 0.020), grow(waist, 0.004)), f("abs(y - 0.985) - 0.024")), "webbing", 0.0055, faces=300, error=0.02, reach=1.3, rig="hips")
m.box((0.060, 0.044, 0.012), hard, (0, 0, 0), 0.005, m=stick(waist, 0, 0.985, out=0.024), rig="hips")
for a in (52, 74, -50, 128, -128):
    pouch(m, (0.056, 0.092, 0.036), stick(waist, 0, 0.975, toward=a, out=0.018), COYOTE, flap=0.4, tape=STRAP if a > 100 or a < -100 else None, rig="hips")
right = mul([[-1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]], LEG)
near_r = {"op": "place", "of": leg(0.006, False)["of"], "matrix": flat(right)}
thigh = inside(right, "tx ty tz", "x")
for y0 in (-0.150, -0.235):
    m.solid(meet(carve(grow(near_r, 0.012), grow(near_r, 0.0)), f(f"{thigh} abs(ty - ({y0})) - 0.016")), "webbing", 0.0055, faces=200, error=0.02, reach=1.2, rig="thigh")
hold = mul(right, shift(0.118, -0.170, 0.012), rot("y", 90))
m.look("holster", "#57483A", layer(tone="1 + noise(420, 1)*0.06"), layer(tone="1 - 0.45*line(abs(lx - 0.004) - 0.028, 0.0011)"), rough=0.5)
m.solid(join(join(brick((0.004, -0.030, 0.012), (0.034, 0.078, 0.020), 0.012), brick((0.006, 0.040, 0.010), (0.038, 0.034, 0.022), 0.012), k=0.01), brick((0, 0.0, -0.012), (0.046, 0.085, 0.006), 0.005)), "holster", 0.0050, hold, faces=280, error=0.02, reach=0.4, rig="thigh")
m.look("gun", "#1C1D1F", layer(tone="1 - 0.4*(every(ly, 0.005) < 0.001)*(ly > 0.09)"), rough=0.42)
m.solid(join(slab([(-0.038, 0.045), (0.028, 0.045), (0.028, 0.080), (-0.042, 0.080)], "front", -0.012, 0.014, 0.004), slab([(0.004, 0.074), (0.034, 0.070), (0.056, 0.152), (0.026, 0.160)], "front", -0.013, 0.015, 0.005)), "gun", 0.0042, mul(hold, shift(0, -0.008, 0.012)), faces=200, error=0.02, reach=0.4, rig="thigh")
m.save("marine")
