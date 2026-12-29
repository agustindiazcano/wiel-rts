"""City police officer, a man, in a navy uniform with short sleeves, an outer vest and the cap with eight
points. After photographs of American officers; the badge, the patch and the name are inventions."""

from person import *

m = Model("StudioPolice", "person", shoulder=list(SHOULDER), neck=list(NECK), size=2048)
NAVY, NIGHT, BLACK, VEST = "#232B3E", "#1C202B", "#17181A", "#191E2B"
GOLD, SILVER = "#B8923F", "#A9ADB2"
TONE = "#B08468"
LINT = layer(tone="(1 + noise(420, 1)*0.10 + noise(9, 2)*0.10)*(1 + 0.25*clamp(noise(60, 2) - 0.2, 0, 1))")


def torso(k):
    return join(ball((0, 1.33, -0.012), (0.166 + k, 0.218, 0.114 + k)), both(ball((0.075, 1.375, 0.030), (0.080 + k, 0.070 + k, 0.066 + k))), ball((0, 1.08, 0.004), (0.150 + k, 0.20, 0.112 + k)), both(limb((0.04, 1.500, -0.020), (SHOULDER[0] - 0.006, Y - 0.006, Z), 0.046 + k * 0.6, 0.060 + k)), k=0.06)


def arms(k, end):
    return both(limb((0.17, Y - 0.006, Z), (end, Y - 0.002, Z), 0.058 + k, 0.050 + k))


pelvis = lambda k: join(ball((0, 0.930, 0.0), (0.152 + k, 0.105, 0.102 + k)), both(ball((0.07, 0.880, -0.036), (0.076 + k, 0.085, 0.064 + k))), ball((0, 1.02, 0.002), (0.148 + k, 0.08, 0.106 + k)), k=0.06)

# --- Shirt with short sleeves
lo, hi = (-0.52, 0.86, -0.24), (0.52, 1.66, 0.22)
CUFF = 0.415
shirt = m.field("shirt", cached(meet(join(torso(0.016), arms(0.022, 0.46), k=0.045), f("0.955 - y"), f(f"abs(x) - {CUFF + 0.003}")), 0.010, lo, hi))
skin_ = m.field("under", cached(join(torso(0.0), arms(0.0, 0.50), k=0.04), 0.010, lo, hi))
SH = f"{AX} fr = z > 0 - 0.02; ang = atan2(z - ({Z:.5f}), y - {Y:.5f})*0.070 - 0.010; s = ax - 0.300; up = 0 - s/0.040; wd = if(up > 0 - 0.2, 0.031, 0.031*sqrt(clamp(1 - ((up + 0.2)/0.85)^2, 0, 1))); pt = (abs(ang) < wd)*(up < 1)*(up > 0 - 1.05)*(y > 1.25);"
m.look("shirt", NAVY, LINT,
    layer(tone="1 - 0.45*line(x - 0.016, 0.0012)*fr"),
    layer(GOLD, "fr*(hypot(x, every(y, 0.078)) < 0.0052)*(ax < 0.05)", rough=0.5),
    layer(tone=f"1 - 0.40*line(ax - {CUFF - 0.024}, 0.0013)*(y > 1.25)"),
    layer("#141C34", "pt"), layer(SILVER, "pt*star(ang, up*0.040 + 0.006, 0.0135)"),
    layer(GOLD, 'pt*text("POLICE", 0 - ang*sign(x), up*0.040 - 0.0255, 0.0085)'), layer(GOLD, "pt*((abs(ang) > wd - 0.0032) | (up > 0.90))"), lets=SH, rough=0.86)
cloth(m, shirt, skin_, "shirt", 3600, "jacket",
    pin=f"max(max(step({CUFF - 0.012}, {CUFF}, ax)*0.8, step(1.525, 1.545, y)), step(0 - 1.005, 0 - 0.985, 0 - y))",
    open_=f"(ax > {CUFF}) | (y < 0.9575) | ((y > 1.535) & (ax < 0.070))", slack=["if(ax > 0.21, 0.09, 0.03)", "if(ax > 0.21, 0.03, 0.07)", "0.03"], out=0.010, lets=AX,
    relief_=f"{SH} {WEAVE}*0.6 + pt*0.0010 - line(x - 0.016, 0.0012)*fr*0.0009 - line(ax - {CUFF - 0.024}, 0.0013)*0.0009")
throat = limb((0, 1.500, -0.020), (0, 1.585, -0.018), 0.080, 0.066)
stand = carve(meet(carve(grow(throat, 0.005), grow(throat, -0.010)), f("y - 1.586 + z*0.56"), f("1.500 - y")), limb((0, 1.50, 0.055), (0, 1.66, 0.090), 0.008, 0.040))
wing = both({"op": "place", "of": brick((0, 0, 0), (0.026, 0.029, 0.0032), 0.0028), "matrix": flat(mul(shift(0.044, 1.500, 0.066), rot("z", 24), rot("x", -30)))})
m.look("collar", NAVY, LINT, layer(SILVER, 'hypot(abs(x) - 0.050, y - 1.492) < 0.0065', rough=0.35), rough=0.86)
m.solid(join(stand, wing), "collar", 0.0036, faces=800, error=0.02, reach=1.8, rig="body", layer=0, relief=WEAVE)
m.solid(meet(grow(throat, -0.0100), f("y - 1.576 + z*0.50"), f("1.46 - y")), plain(m, "#111214", 0.9), 0.005, faces=140, error=0.02, reach=1.8, rig="body", layer=0)

# --- Trousers and boots
IN = inside(LEG)


def leg(k):
    return moved(meet(join(limb((0, -0.02, -0.004), (0, -0.42, 0.004), 0.086 + k, 0.062 + k), limb((0, -0.42, 0.002), (0, -0.80, -0.018), 0.062 + k, 0.060 + k), ball((0, -0.06, -0.036), (0.079 + k, 0.11, 0.068 + k)), k=0.05), f("0 - 0.812 - y")), LEG)


lo, hi = (-0.34, 0.02, -0.26), (0.34, 1.16, 0.25)
pants = m.field("pants", cached(join(pelvis(0.006), both(leg(0.010)), k=0.045), 0.011, lo, hi))
m.look("pants", NIGHT, LINT,
    layer(tone="1 - 0.5*line(qz + 0.004, 0.0013)*(qx > 0)*(qy < 0.02)"),
    layer(tone="1 - 0.5*line(x, 0.0013)*(y > 0.86)*(z > 0) - 0.5*line(abs(x)*0.6 + y - 1.035, 0.0014)*(z > 0)*(y > 0.90)"), dust(0.12), lets=IN, rough=0.87)
cloth(m, pants, m.field("legs", cached(join(pelvis(-0.006), both(leg(-0.010)), k=0.03), 0.011, lo, hi)), "pants", 3200, "legs",
    pin="max(step(0.955, 0.975, y), step(0 - 0.130, 0 - 0.118, 0 - y))", open_="(y > 1.035) | (qy < 0 - 0.808)",
    slack=["0.02", "0.05 + 0.07*step(0 - 0.55, 0 - 0.25, 0 - y)", "0.02"], out=0.010, lets=IN, relief_=f"{WEAVE}*0.6")
boots(m, "#1D1D1F", "#161617", "#101011", "#0B0B0C", dirt=0.10, rough=0.42)

# --- Bare arms, with a watch
fist = join(hand(), limb((0, 0.030, 0), (0, 0, 0), 0.0290, 0.0268, (1.12, 1, 0.82)), k=0.012)
inner = lambda s: moved(s, HAND)
bare = join(limb((0.30, Y, Z), (ELBOW - 0.03, Y - 0.002, Z), 0.049, 0.043), limb((ELBOW - 0.03, Y - 0.002, Z), (WRIST, Y, Z), 0.043, 0.0275), ball((ELBOW + 0.070, Y + 0.004, Z + 0.010), (0.085, 0.040, 0.041)), ball((ELBOW + 0.075, Y - 0.002, Z - 0.012), (0.090, 0.038, 0.036)), ball((ELBOW - 0.075, Y + 0.012, Z), (0.075, 0.040, 0.042)), k=0.025)
m.look("skin", TONE,
    layer(tone="1 + noise_at(lx, ly, lz, 50, 3)*0.08 + noise(240, 2)*0.05"),
    layer(mask="clamp(0 - ny, 0, 1)*(ly < 0.01)", tint=[1.14, 1.04, 1.02]),
    layer(mask="exp(0 - ((ly + 0.092)/0.010)^2)*(lz < 0)*0.35", tint=[0.95, 0.75, 0.75]),
    layer(tone="1 - clamp(1 - abs(noise_at(lx, ly*3, lz, 60, 2))*9, 0, 1)*0.10"),
    layer("#4A3224", "(noise_at(lx*1.0, ly*0.18, lz, 700, 1) > 0.30)*step(0.02, 0.08, ly)*(1 - step(0.20, 0.30, ly))*0.30*(ny > 0 - 0.3)"), rough=0.62)
m.solid(meet({"op": "place", "of": join(moved(bare, np.linalg.inv(np.array(HAND)).tolist()), fist, k=0.012), "matrix": flat(shift(0, 0, 0))}, f(f"y - {WRIST - 0.375:.4f}")), "skin", 0.0034, HAND, mirror=True, faces=2000, error=0.02, reach=0.6, rig="arm", dense=1.1, relief="noise_at(lx, ly*2.5, lz, 220, 2)*0.00016")
watch = mul(HAND, shift(0, 0.040, 0))
wrist = moved(bare, np.linalg.inv(np.array(watch)).tolist())
m.solid(meet(carve(grow(wrist, 0.0035), grow(wrist, -0.001)), f("abs(y) - 0.0095")), plain(m, "#131416", 0.6), 0.0032, watch, faces=150, error=0.02, reach=0.2, rig="arm")
face_ = mul(watch, shift(0, 0, -0.0345), rot("y", 180))
m.look("dial", "#1A1B1D", layer("#0A0B0D", "hypot(lx, ly) < 0.0155", rough=0.1), layer("#D8DAD8", "(hypot(lx, ly) < 0.0150)*(hypot(lx, ly) > 0.0125)*(every(atan2(ly, lx), 0.5236) < 0.06)"), layer("#D8DAD8", "(line(lx, 0.0009)*(ly > 0)*(ly < 0.011)) | (line(ly - lx*0.5, 0.0011)*(lx > 0)*(lx < 0.008))"), rough=0.35)
m.lathe([(0, 0.0185), (0.7, 0.0185), (1, 0.0165), (1, 0)], (0, 0, 0), (0, 0, 0.0095), "dial", 20, matrix=flat(face_), rig="arm", dense=2)

# --- Vest over the shirt
core = torso(0.016)
lets = "bx = abs(x);"
shape = join(meet(grow(core, 0.017), f("1.055 - y")), meet(slab(soft([(-0.125, 1.10), (0.125, 1.10), (0.125, 1.34), (0.085, 1.43), (-0.085, 1.43), (-0.125, 1.34)], 0.02), "front", -0.3, 0.3), grow(core, 0.026), k=0.01), k=0.012)
holes = [both(limb((0.212, 1.365, -0.022), (0.212, 1.62, -0.022), 0.086, 0.094, (1, 1, 1.15))), limb((0, 1.550, -0.02), (0, 1.75, 0.0), 0.088, 0.115), limb((0, 1.470, 0.18), (0, 1.62, 0.12), 0.046, 0.096)]
vest = m.field("vest", cached(carve(carve(shape, *holes, k=0.012), grow(core, -0.010)), 0.005, (-0.25, 1.0, -0.22), (0.25, 1.62, 0.22)))
PANEL = "fp = (z > 0)*(abs(x) < 0.078)*(abs(y - 1.372) < 0.026); bp = (z < 0)*(abs(x) < 0.120)*(abs(y - 1.365) < 0.042); ar = atan2(x, abs(z) + 0.05)*0.18; fl = (y > 1.070)*(y < if(z > 0, 1.335, 1.300)); rw = fl*(fract((y - 1.070)/0.038) < 0.64); sw = line(every(ar, 0.0385), 0.0012)*rw;"
m.look("vest", VEST, LINT, layer("#212738", "rw"), layer(tone="1 - 0.55*sw"), layer("#10131C", "fp | bp"),
    layer("#E4E6E4", 'fp*text("POLICE", x, y - 1.372, 0.030)', rough=0.6), layer("#E4E6E4", 'bp*text("POLICE", 0 - x, y - 1.365, 0.050)', rough=0.6),
    layer(tone="1 - 0.5*line(abs(x) - 0.118, 0.0014)*(y > 1.07)*(y < 1.34)"), lets=PANEL, rough=0.88)
m.solid(vest, "vest", 0.0056, faces=2300, error=0.02, reach=1.8, rig="body", dense=1.15, relief=f"{PANEL} {WEAVE} + rw*0.0017 - sw*0.0015 + (fp | bp)*0.0016")
place = lambda x, y, out=0.026, **kw: stick(core, x, y, out=out, **kw)
hide = BLACK
for x in (-0.095, -0.050):
    pouch(m, (0.040, 0.098, 0.028), place(x, 1.125), VEST, flap=0.34, clip="#0E0F10", tape="#232A3B", faces=130)
pouch(m, (0.082, 0.078, 0.028), place(0.022, 1.118), VEST, flap=0.5, clip="#0E0F10", tape="#232A3B", faces=130)
pouch(m, (0.048, 0.115, 0.034), place(0.100, 1.128), VEST, flap=0.12, faces=130)
black = plain(m, "#1B1C1E", 0.5, 0.6)
# Camera of the body, in the middle of the chest
cam = place(0.0, 1.245, out=0.030)
m.look("camera", "#17181A", layer("#3A3D42", "hypot(lx, ly - 0.014) < 0.0105", rough=0.2), layer("#050506", "hypot(lx, ly - 0.014) < 0.0075", rough=0.08), layer("#D01414", "hypot(lx - 0.017, ly + 0.024) < 0.0028"), layer("#8E949A", 'text("REC", lx, ly + 0.014, 0.007)'), rough=0.45)
m.box((0.050, 0.072, 0.020), "camera", (0, 0, 0.006), 0.006, m=cam, rig="body", segments=2, dense=1.6)
# Radio on the chest, with its microphone at the shoulder
radio = place(0.100, 1.150, out=0.034)
m.box((0.040, 0.098, 0.028), black, (0, 0.030, 0.016), 0.006, m=radio, rig="body")
m.rod((0.011, 0.075, 0.016), (0.011, 0.185, 0.010), 0.0048, black, 8, 0.0034, matrix=flat(radio), rig="body")
m.rod((-0.010, 0.075, 0.018), (-0.010, 0.094, 0.018), 0.0070, black, 10, matrix=flat(radio), rig="body")
mic = place(0.098, 1.440, out=0.032, turn=8)
m.look("mic", "#1A1B1D", layer("#040404", "(abs(ly + 0.004) < 0.017)*(abs(lx) < 0.014)*(every(ly, 0.005) < 0.0012)*(lz > 0.008)"), rough=0.5)
m.box((0.044, 0.062, 0.026), "mic", (0, 0, 0.004), 0.007, m=mic, rig="body", segments=2)
m.tube([at(mic, (0, -0.030, 0.004)), at(mic, (0.010, -0.060, 0.004)), at(place(0.128, 1.32, out=0.034), (0, 0, 0)), at(place(0.122, 1.265, out=0.036), (0, 0, 0)), at(radio, (-0.010, 0.090, 0.020))], 0.0032, plain(m, "#121314", 0.55), 6, 3, rig="body", smooth=80)


# --- Badge and name
def shield(name):
    m.look(name, GOLD, layer(tone="0.92 + 0.22*cos(a*24)"), layer(SILVER, "r < 0.0160"), layer("#1C2C55", "r < 0.0118"), layer("#D8B050", "star(lx, ly - 0.002, 0.0106)"),
        layer("#1C2C55", "(abs(ly - 0.0245) < 0.0050)*(abs(lx) < 0.020)"), layer("#D8B050", 'text("POLICE", lx, ly - 0.0245, 0.0062)'), rough=0.28, lets="r = hypot(lx, ly - 0.002); a = atan2(lx, ly - 0.002);")


shield("badge")
rim = [(0.000, -0.038), (0.014, -0.030), (0.023, -0.014), (0.024, 0.006), (0.021, 0.020), (0.024, 0.031), (0.012, 0.030), (0.0, 0.036)]
rim += [(-x, y) for x, y in rim[-2:0:-1]]
badge = dict(dense=2.6, relief="r = hypot(lx, ly - 0.002); 0.0012*cos(atan2(lx, ly)*24)*(r > 0.016) + 0.0012*(r < 0.016)")
m.prism(rim, "front", 0, 0.0035, "badge", rig="body", matrix=flat(place(0.092, 1.318, out=0.030)), **badge)
m.look("name", GOLD, layer("#0A0A0A", 'text("RIVERA", lx, ly, 0.0085)'), rough=0.30)
m.box((0.062, 0.015, 0.003), "name", (0, 0, 0), 0.001, m=place(-0.088, 1.318, out=0.028), rig="body", segments=1, dense=2.2)

# --- Duty belt
waist = join(pelvis(0.012), meet(torso(0.018), f("1.06 - y"), f("y - 1.0")), k=0.01)
round_ = join(pelvis(0.012), torso(0.018))
BELT = "bk = (abs(x) < 0.030)*(abs(y - 0.999) < 0.024)*(z > 0); ho = (abs(x) < 0.020)*(abs(y - 0.999) < 0.014);"
m.look("belt", BLACK, layer(tone="1 + noise(420, 1)*0.06 - 0.45*line(abs(y - 0.999) - 0.022, 0.0009)*(fract((x + z)/0.0045) < 0.62)"), layer("#8A8E92", "bk*!ho", rough=0.30),
    layer(tone="1.5", mask="(abs(abs(atan2(x, z)) - 0.62) < 0.07) | (abs(abs(atan2(x, z)) - 2.5) < 0.07)"), lets=BELT, rough=0.42)
m.solid(meet(carve(grow(round_, 0.008), grow(round_, -0.004)), f("abs(y - 0.999) - 0.027")), "belt", 0.0046, faces=560, error=0.02, reach=1.3, rig="hips", relief=f"{BELT} bk*0.002")
on_belt = lambda a, y, out: stick(round_, 0, y, toward=a, out=out, lean=0.0)
for a, w, h, d, fl in ((40, 0.036, 0.098, 0.028, 0.34), (27, 0.036, 0.098, 0.028, 0.34), (150, 0.080, 0.076, 0.026, 0.55), (-150, 0.080, 0.076, 0.026, 0.55), (-42, 0.038, 0.105, 0.034, 0.30), (112, 0.050, 0.085, 0.032, 0.4)):
    pouch(m, (w, h, d), on_belt(a, 0.992, 0.008), "#1B1C1E", flap=fl, rig="hips", rough=0.45, faces=110)
# Baton, lamp and holster with its pistol
stick_ = on_belt(82, 0.960, 0.028)
m.lathe([(0, 0), (0, 0.012), (0.04, 0.0135), (0.40, 0.0135), (0.42, 0.011), (0.98, 0.011), (1, 0.008), (1, 0)], (0, 0.090, 0), (0, -0.130, 0), black, 12, matrix=flat(stick_), rig="hips")
hold = on_belt(-88, 0.915, 0.022)
m.look("holster", "#18191B", layer(tone="1 + noise(420, 1)*0.06 - 0.4*line(abs(lx - 0.004) - 0.026, 0.0010)*(fract(ly/0.0045) < 0.62)"), rough=0.42)
m.solid(join(join(brick((0.004, -0.020, 0.014), (0.031, 0.070, 0.019), 0.012), brick((0.006, 0.045, 0.012), (0.036, 0.032, 0.022), 0.012), k=0.01), brick((0, 0.080, -0.002), (0.024, 0.045, 0.005), 0.004)), "holster", 0.0048, hold, faces=360, error=0.02, reach=0.4, rig="hips")
m.look("gun", "#1C1D1F", layer(tone="1 - 0.4*(every(ly, 0.005) < 0.001)*(ly > 0.095)"), rough=0.42)
m.solid(join(slab([(-0.034, 0.052), (0.028, 0.052), (0.028, 0.088), (-0.040, 0.088)], "front", -0.012, 0.014, 0.004), slab([(0.004, 0.082), (0.034, 0.078), (0.056, 0.160), (0.026, 0.168)], "front", -0.013, 0.015, 0.005)), "gun", 0.0042, mul(hold, shift(0, -0.012, 0.014)), faces=200, error=0.02, reach=0.4, rig="hips")


# --- Head: a wider face
def face(v):
    v = v.copy()
    low = np.exp(-(((v[:, 1] + 0.060) / 0.035) ** 2)) * np.clip((v[:, 2] + 0.10) / 0.05, 0, 1)
    v[:, 0] *= 1 + 0.045 * low
    nose = np.exp(-((v[:, 0] / 0.013) ** 2) - ((v[:, 1] + 0.022) / 0.016) ** 2) * (v[:, 2] > 0.01)
    v[:, 2] += 0.0022 * nose
    brow = np.exp(-(((v[:, 1] - 0.016) / 0.010) ** 2)) * (v[:, 2] > 0)
    v[:, 2] += 0.0012 * brow
    return v


skull = head(m, "police", TONE, "#8E5348", "#2B1D13", "#2A1D14", "#4F5B4A", face, stubble=0.45, faces=3900, thick=0.0060)

# --- Cap with eight points
CAP = mul(shift(*EYES), size(1.085), shift(0, 0.054, -0.071), rot("x", -5))
m.curve("flare", (-0.02, 1.0), (0.024, 1.0), (0.036, 1.055), (0.058, 1.23), (0.068, 1.215))
RING = "a = atan2(x/0.0870, z/0.1090); r = hypot(x/0.0870, z/0.1090);"
crown = meet(f(f"{RING} (r - flare(y)*(1 + 0.045*step(0.026, 0.056, y)*(abs(cos(a*4)) - 0.55)))*0.088", True), f(f"{RING} y - 0.066 - 0.006*clamp(1 - r, 0, 1) - z*0.10 + 0.0015*noise(30, 2)", True), f("0 - 0.010 - y"), k=0.005)
cap = carve(crown, f(f"{RING} max((r - 0.93)*0.09, y - 0.050)"))
m.look("cap", NAVY, LINT, layer("#14161B", "(ly < 0.024)*(ly > 0 - 0.009)"), layer(tone="1 - 0.45*line(every(a + 0.3927, 0.7854)*0.1, 0.0011)*(ly > 0.03)*(hypot(lx, lz) > 0.05) - 0.45*line(ly - 0.0245, 0.0012)"),
    layer("#0E0F12", "(r < 0.95)*(ly < 0.045)"), lets="a = atan2(lx/0.0870, lz/0.1090); r = hypot(lx/0.0870, lz/0.1090);", rough=0.86)
m.solid(cap, "cap", 0.0042, CAP, faces=1300, error=0.02, reach=0.4, rig="head", relief=f"{WEAVE} - line(ly - 0.0245, 0.0012)*0.001")
m.look("patent", "#0C0C0E", rough=0.15)
visor = meet(f("ang = atan2(x, z); e = clamp(ang/1.09, 0 - 1, 1); out = 0.050*cos(e*1.54)^0.75; r = hypot(x/0.0890, z/0.1115); max((r - 1)*0.095 - out, (0.985 - r)*0.095)"),
    f("reach = clamp((hypot(x/0.0890, z/0.1115) - 1)*0.095, 0, 0.06); abs(y + 0.003 + reach*0.50 + 0.012*(x/0.089)^2) - 0.0022"), f("0.030 - z"))
m.solid(visor, "patent", 0.0026, CAP, faces=460, error=0.02, reach=0.4, rig="head", smooth=70)
m.look("gold", GOLD, layer(tone="1 + noise(420, 1)*0.05 - 0.25*(every(lx, 0.004) < 0.0006)"), rough=0.32)
m.solid(meet(f("abs(hypot(x/0.0885, z/0.1108) - 1.018)*0.095 - 0.0024"), f("abs(y - 0.0045) - 0.0055"), f("0.010 - z")), "gold", 0.0030, CAP, faces=260, error=0.02, reach=0.4, rig="head")
for x in (1, -1):
    m.lathe([(0, 0.0065), (0.6, 0.006), (1, 0.003), (1, 0)], (x * 0.0885, 0.0045, 0.012), (x * 0.0935, 0.0045, 0.0125), GOLD, 12, matrix=flat(CAP), rig="head")
m.prism([(x * 0.86, y * 0.86) for x, y in rim], "front", 0, 0.003, "badge", rig="head", matrix=flat(mul(CAP, shift(0, 0.046, 0.1300), rot("x", 35))), **badge)
m.save("police")
