"""Smoke sheets: simulates an explosion and a burning wreck, and writes their frames as pictures.

    python tools/smoke-lab/smoke.py simulate blast|fire FOLDER [cells across]     # needs numpy, scipy and gcc
    python tools/smoke-lab/smoke.py preview FOLDER                                # how both look under the sun
    python tools/smoke-lab/smoke.py pack FOLDER assets/smoke                      # the pictures the game embeds

A gas on a staggered grid: MacCormack advection, buoyancy, vorticity confinement and an exact pressure solve
(Fourier across, cosines along the height, so the floor is solid). Each kept frame is seen along Z and becomes
opacity, heat, the light that arrives from six sides, and how far the gas moves until the next frame.
"""
import math
import os
import sys
import time
from pathlib import Path

import numpy as np

CELL, FRAMES = 256, 32
# Seen from above too, from this many degrees over the ground, in half the frames
HIGH, ABOVE = 60.0, FRAMES // 2
MOVE = 64  # cell of the motion picture

# name: meters across and high, seconds, extinction per meter. In the order of the sheet.
# The three that blow up also say: size of the ball, how hard it pushes, how much of that goes up, lift of the heat,
# weight of the smoke, how the heat is lost, how the smoke is, and how hot it starts.
KINDS = {
    # Fuel: a ball of fire that turns into black smoke
    "blast": dict(wide=16.0, high=17.0, dur=6.0, thick=3.4, ball=1.20, push=22.0, up=0.0, lift=16.0, weight=0.15, cool=(0.22, 1.6), thin=0.02, hot=1.0),
    "fire": dict(wide=8.0, high=15.0, dur=3.2, thick=3.0),
    # Grenade or shell on hard ground: a flash, and gray smoke that opens low
    "shell": dict(wide=16.0, high=13.0, dur=5.0, thick=2.2, ball=1.05, push=30.0, up=0.0, lift=5.0, weight=0.5, cool=(2.6, 9.0), thin=0.05, hot=0.95),
    # The same in loose ground: earth thrown up, that falls and spreads
    "dirt": dict(wide=16.0, high=17.0, dur=5.0, thick=3.0, ball=1.00, push=20.0, up=1.0, lift=3.0, weight=2.6, cool=(4.5, 12.0), thin=0.04, hot=0.75),
}


def solver():
    """The loops of gas.c, built once for this processor."""
    import ctypes
    import subprocess
    import tempfile
    src = Path(__file__).with_name("gas.c")
    lib = Path(tempfile.gettempdir()) / f"wiel_gas_{int(src.stat().st_mtime)}.dll"
    if not lib.exists():
        mine = lib.with_suffix(f".{time.time_ns()}")
        subprocess.run(["gcc", "-O3", "-march=native", "-ffast-math", "-fopenmp", "-shared", "-static", str(src), "-o", str(mine)], check=True)
        try:
            mine.replace(lib)
        except PermissionError:  # another run built it first and has it open
            lib = mine
    dll = ctypes.CDLL(str(lib))

    def door(f):
        def call(*args):
            shape = args[0].shape
            sent, sized = [], False
            for a in args:
                if isinstance(a, np.ndarray):
                    assert a.dtype == np.float32 and a.flags.c_contiguous
                    sent.append(a.ctypes.data_as(ctypes.c_void_p))
                else:
                    if not sized:  # the size goes after the first group of arrays
                        sent += [ctypes.c_int(n) for n in shape]
                        sized = True
                    sent.append(ctypes.c_float(a))
            f(*sent)
        f.restype = None
        return call

    return door(dll.trace), door(dll.correct), door(dll.forces)


def cloud(shape, scale, seed):
    """Smooth noise around 0, periodic: `scale` in cells. Drawn on a grid of 64, so drafts and finals share their shape."""
    from scipy.ndimage import gaussian_filter, map_coordinates
    k = 64 / shape[0]
    small = (64, max(int(round(shape[1] * k)), 2), 64)
    n = gaussian_filter(np.random.default_rng(seed).standard_normal(small).astype(np.float32), scale * k, mode="wrap")
    at = np.meshgrid(*[(np.arange(m) + 0.5) * q / m - 0.5 for m, q in zip(shape, small)], indexing="ij", sparse=True)
    n = map_coordinates(n / n.std(), np.broadcast_arrays(*at), order=1, mode="grid-wrap")
    return n.astype(np.float32)


class Gas:
    def __init__(self, kind, cells):
        from scipy import fft
        self.fft = fft
        self.trace, self.correct, self.forces = solver()
        self.kind, k = kind, KINDS[kind]
        self.dx = k["wide"] / cells
        nx, ny = cells, fft.next_fast_len(int(round(k["high"] / self.dx)))
        self.shape = s = (nx, ny, nx)
        z = lambda: np.zeros(s, np.float32)
        self.u, self.v, self.w, self.T, self.rho, self.fuel = z(), z(), z(), z(), z(), z()
        self.a, self.b, self.c, self.nu, self.nv, self.nw = z(), z(), z(), z(), z(), z()
        kx = (2 * np.cos(2 * np.pi * np.arange(nx) / nx) - 2)[:, None, None]
        ky = (2 * np.cos(np.pi * np.arange(ny) / ny) - 2)[None, :, None]
        kz = (2 * np.cos(2 * np.pi * np.arange(nx // 2 + 1) / nx) - 2)[None, None, :]
        lap = kx + ky + kz
        lap[0, 0, 0] = 1
        self.inv = (1 / lap).astype(np.float32)
        self.inv[0, 0, 0] = 0
        ax = (np.arange(nx, dtype=np.float32) + 0.5) * self.dx - k["wide"] / 2
        self.X, self.Y, self.Z = np.meshgrid(ax, (np.arange(ny, dtype=np.float32) + 0.5) * self.dx, ax, indexing="ij", sparse=True)
        self.t = 0.0
        self.start()

    def start(self):
        m = 1 / self.dx
        r = np.sqrt(self.X**2 + ((self.Y - 0.7) * 1.1) ** 2 + self.Z**2)
        if self.kind != "fire":
            k = KINDS[self.kind]
            seed = int(os.environ.get("SEED", 40))
            lumps = 0.20 * cloud(self.shape, 0.36 * m, seed) + 0.09 * cloud(self.shape, 0.16 * m, seed + 1)
            ball = np.clip((k["ball"] + lumps - r) / 0.25, 0, 1)
            self.fuel[:] = self.rho[:] = ball
            self.T[:] = ball * k["hot"]
            self.kick = np.maximum(1 + 0.30 * cloud(self.shape, 0.50 * m, seed + 2) + 0.65 * cloud(self.shape, 0.20 * m, seed + 3), -0.3)
            if k["up"]:  # a fan of jets instead of a ball
                out = np.sqrt(self.X**2 + self.Z**2)
                self.v += k["up"] * ball * np.clip(17.0 * np.exp(-(out / 0.75) ** 2) + 4.0 * self.kick, 0, 26)
            # Stirs the ball in lumps that grow with it
            self.stir = [[cloud(self.shape, z * m, seed + 4 + i + 3 * j) for i in range(3)] for j, z in enumerate((0.55, 0.26))]
        else:
            self.flicker = [cloud(self.shape, s * m, 7 + i) for i, s in enumerate((0.35, 0.16))]

    def project(self, source=None):
        f, dx = self.fft, self.dx
        u, v, w = self.u, self.v, self.w
        v[:, 0] = 0
        div = np.roll(u, -1, 0) - u + np.roll(w, -1, 2) - w - v
        div[:, :-1] += v[:, 1:]
        if source is not None:
            div -= source * dx
        h = f.dct(div, 2, axis=1, workers=-1)
        h = f.rfft(h, axis=2, workers=-1)
        h = f.fft(h, axis=0, workers=-1, overwrite_x=True)
        h *= self.inv
        h = f.ifft(h, axis=0, workers=-1, overwrite_x=True)
        h = f.irfft(h, n=self.shape[2], axis=2, workers=-1)
        p = f.idct(h, 2, axis=1, workers=-1).astype(np.float32)
        u -= p - np.roll(p, 1, 0)
        w -= p - np.roll(p, 1, 2)
        v[:, 1:] -= p[:, 1:] - p[:, :-1]

    def carry(self, f, off, h, k):
        self.trace(f, self.u, self.v, self.w, *off, h, self.a)
        self.trace(self.a, self.u, self.v, self.w, *off, -h, self.b)
        self.correct(f, self.a, self.b, k, self.c)
        return self.c

    def step(self, limit):
        top = max(float(np.abs(q).max()) for q in (self.u, self.v, self.w))
        dt = min(limit, 0.035, 2.6 * self.dx / max(top, 1e-3))
        blast, k = self.kind != "fire", KINDS[self.kind]
        source = None
        if blast:
            left = max(0.0, 1 - self.t / 0.30)
            if left > 0:
                dt = min(dt, 0.012)
                source = self.fuel * self.kick * (k["push"] * left)
            stir = 26.0 * dt * np.exp(-self.t / 0.8)
            for i, q in enumerate((self.u, self.v, self.w)):
                q += stir * self.rho * (self.stir[0][i] * 0.8 + self.stir[1][i])
        else:
            base = np.clip((0.95 - np.sqrt(self.X**2 + self.Z**2) + 0.25 * np.roll(self.flicker[0], int(self.t * 3 / self.dx), 1)) / 0.35, 0, 1) * np.clip((0.8 - self.Y) / 0.4, 0, 1)
            hot = base * np.clip(0.75 + 0.45 * np.roll(self.flicker[1], int(self.t * 4 / self.dx), 1), 0, 1.3)
            np.maximum(self.T, hot, out=self.T)
            np.maximum(self.rho, base, out=self.rho)
            self.u += dt * 4 * base * np.roll(self.flicker[0], int(self.t * 5 / self.dx), 1)
            self.w += dt * 4 * base * np.roll(self.flicker[0], int(self.t * 5 / self.dx), 0)
            source = base * 1.6
        self.forces(self.u, self.v, self.w, self.T, self.rho, self.dx, dt, k["lift"] if blast else 14.0, k["weight"] if blast else 0.15, 2.0 + 9.0 * float(np.exp(-self.t / 0.9)) if blast else 4.0, self.a, self.b, self.c, self.nu)
        self.project(source)
        h = dt / self.dx
        for f, off, out in ((self.u, (0, 0.5, 0.5), self.nu), (self.v, (0.5, 0, 0.5), self.nv), (self.w, (0.5, 0.5, 0), self.nw)):
            out[:] = self.carry(f, off, h, 0.9)
        for f in (self.T, self.rho, self.fuel) if blast else (self.T, self.rho):
            f[:] = self.carry(f, (0.5, 0.5, 0.5), h, 1.0)
        self.u, self.nu, self.v, self.nv, self.w, self.nw = self.nu, self.u, self.nv, self.v, self.nw, self.w
        T = self.T
        T -= dt * T * ((k["cool"][0] + k["cool"][1] * T * T) if blast else (0.35 + 1.1 * T * T))
        self.rho *= np.exp(-dt * (k["thin"] if blast else 0.16))
        # Nothing comes back through the sides nor piles up under the lid
        self.t += dt
        return dt


def tilted(g, q):
    """`q` turned so that an eye at `HIGH` degrees looks along -Z: its height goes from -wide/2 to `high`."""
    from scipy.ndimage import map_coordinates
    nx, ny, nz = q.shape
    a, half = math.radians(HIGH), nz / 2
    up, out = np.arange(ny + nz // 2) - half + 0.5, np.arange(ny + nz // 2) - half + 0.5  # in cells, from the point on the ground
    y = up[:, None] * math.cos(a) + out[None] * math.sin(a)
    z = -up[:, None] * math.sin(a) + out[None] * math.cos(a)
    # Under the ground there is nothing
    in_ = np.clip(y + 0.5, 0, 1)
    at = np.stack([np.maximum(y - 0.5, 0), z + half - 0.5])
    return np.stack([map_coordinates(q[i], at, order=1, mode="constant") * in_ for i in range(nx)]).astype(np.float32)


def look(g, moved, thick, above=False):
    """What is seen along -Z (the eye is at +Z): opacity, heat, six lights and motion, at the size of the grid."""
    rho, dx, T = np.clip(g.rho, 0, 1.2), g.dx, g.T
    if above:
        a = math.radians(HIGH)
        moved = [tilted(g, moved[0]), tilted(g, moved[1] * math.cos(a) - moved[2] * math.sin(a))]
        rho, T = tilted(g, rho), tilted(g, T)
    else:
        moved = moved[:2]
    s = rho * (thick * dx)
    ahead = np.cumsum(s[:, :, ::-1], 2)[:, :, ::-1] - s  # between here and the eye
    seen = np.exp(-ahead) * (1 - np.exp(-s))
    total = seen.sum(2)
    alpha = 1 - np.exp(-s.sum(2))
    safe = np.maximum(total, 1e-5)
    heat = (seen * np.clip((T - 0.10) / 0.8, 0, 1) ** 1.5).sum(2) / safe
    lights = []
    for axis, flip in ((0, True), (0, False), (1, True), (1, False), (2, True), (2, False)):  # from +X -X +Y -Y +Z -Z
        q = np.flip(s, axis) if flip else s
        d = np.cumsum(q, axis)
        d = (np.flip(d, axis) if flip else d) - 0.5 * s
        # Light that bounces inside reaches further than a straight ray
        lit = 0.72 * np.exp(-0.75 * d) + 0.28 * np.exp(-0.16 * d)
        lights.append((seen * lit).sum(2) / safe)
    move = [(seen * m).sum(2) / safe for m in moved]
    return dict(alpha=alpha, heat=heat, lights=np.stack(lights), move=np.stack(move))


def times(kind):
    d = KINDS[kind]["dur"]
    if kind != "fire":  # packed at the start, where everything happens
        return 0.02 + (d - 0.02) * (np.arange(FRAMES) / (FRAMES - 1)) ** 2.0
    return 5.0 + d / FRAMES * np.arange(FRAMES + 8)


def simulate(kind, out, cells):
    g = Gas(kind, cells)
    marks, frames, over, began, steps = times(kind), [], [], time.time(), 0
    since = [np.zeros(g.shape, np.float32) for _ in range(3)]  # moved since the last picture from above
    thick = KINDS[kind]["thick"]
    for n, mark in enumerate(marks):
        moved = [np.zeros(g.shape, np.float32) for _ in range(3)]
        while g.t < mark - 1e-6:
            dt = g.step(mark - g.t)
            steps += 1
            if n:
                moved[0] += g.u * dt
                moved[1] += g.v * dt
                moved[2] += g.w * dt
        f = look(g, moved, thick)
        frames.append(f)
        for s, m in zip(since, moved):
            s += m
        if n % 2 == 0:
            over.append(look(g, since, thick, True))
            for s in since:
                s[:] = 0
        print(f"{kind} {n + 1}/{len(marks)} t {g.t:.2f} steps {steps} {time.time() - began:.0f} s alpha {f['alpha'].max():.2f} heat {f['heat'][f['alpha'] > 0.3].max(initial=0):.2f}", flush=True)
    side, top = whole(kind, frames, FRAMES), whole(kind, over, ABOVE)
    np.savez_compressed(Path(out) / f"{kind}.npz", dx=g.dx, times=marks[:FRAMES], **side, **{f"top_{k}": v for k, v in top.items()})


def whole(kind, frames, count):
    """All the pictures of one view. The end of a fire melts into its beginning."""
    pic = {k: np.stack([f[k] for f in frames]).astype(np.float32) for k in frames[0]}
    # The motion of a frame goes to the next one, and here it came from the one before
    pic["move"] = np.concatenate([pic["move"][1:], pic["move"][-1:]])
    if kind == "fire":
        k, extra = pic["alpha"][:, None], len(frames) - count
        for name in ("heat", "lights", "move"):
            a = pic["alpha"] if name == "heat" else k
            pic[name] = pic[name] * a
        for i in range(extra):
            w = i / extra
            for name in pic:
                pic[name][i] = pic[name][count + i] * (1 - w) + pic[name][i] * w
        for name in pic:
            pic[name] = pic[name][:count]
        for name in ("heat", "lights", "move"):
            a = pic["alpha"] if name == "heat" else pic["alpha"][:, None]
            pic[name] = pic[name] / np.maximum(a, 1e-5)
    return pic


def cells_of(folder, kind, above=False):
    """Every frame cut to its own window and enlarged to a cell. Windows are cx, cy, half width, half height."""
    from scipy.ndimage import gaussian_filter, map_coordinates
    d = np.load(Path(folder) / f"{kind}.npz")
    dx, times_ = float(d["dx"]), d["times"]
    d = {k: d[("top_" if above else "") + k] for k in ("alpha", "heat", "lights", "move")}
    wide, high = KINDS[kind]["wide"], KINDS[kind]["high"]
    ax, ay = (np.arange(d["alpha"].shape[1]) + 0.5) * dx - wide / 2, (np.arange(d["alpha"].shape[2]) + 0.5) * dx
    base = wide / 2 if above else 0.0  # what the picture shows under the point on the ground
    ay = ay - base
    out = []
    for n in range(len(d["alpha"])):
        al = d["alpha"][n]
        # Gone before the edges of what was simulated
        al = al * np.clip((wide / 2 - np.abs(ax)) / (0.12 * wide), 0, 1)[:, None] * np.clip((high - ay) / ((0.45 if kind == "fire" else 0.15) * high), 0, 1)[None]
        if above:
            al = al * np.clip((ay + base) / (0.12 * wide), 0, 1)[None]
            on = al > 0.015
            xs, ys = ax[on.any(1)], ay[on.any(0)]
            half = max(np.abs(xs).max(), (ys.max() - ys.min()) / 2) * 1.06 + 0.2
            win = np.array([0.0, (ys.max() + ys.min()) / 2, half, half])
        elif kind == "fire":
            win = np.array([0.0, high / 2 - 0.2, wide / 2, high / 2 + 0.2])
        else:
            on = al > 0.015
            xs, ys = ax[on.any(1)], ay[on.any(0)]
            half = max(np.abs(xs).max(), (ys.max() + 0.3) / 2) * 1.06
            win = np.array([0.0, half - 0.35, half, half])
        def grab(img, size, spread=0):
            u = (np.arange(size) + 0.5) / size * 2 - 1
            px = (win[0] + u * win[2] + wide / 2) / dx - 0.5
            py = (win[1] - u * win[3] + base) / dx - 0.5
            gx, gy = np.meshgrid(px, py)
            src = gaussian_filter(img, spread) if spread else img
            return map_coordinates(src, [gx, np.maximum(gy, 0)], order=1 if spread else 3, mode="nearest") * (gy > -1.5)
        def filled(img):
            """Colors go on outside the smoke, so its edge does not take them from nothing."""
            near = gaussian_filter(img * al, 3) / np.maximum(gaussian_filter(al, 3), 1e-4)
            k = np.clip(al / 0.1, 0, 1)
            return img * k + near * (1 - k)
        out.append(dict(win=win, alpha=np.clip(grab(al, CELL), 0, 1), heat=np.clip(grab(filled(d["heat"][n]), CELL), 0, 1),
            lights=np.clip(np.stack([grab(filled(c), CELL) for c in d["lights"][n]]), 0, 1),
            move=np.stack([grab(filled(c), MOVE, 1.5) for c in d["move"][n]])))
    return out, times_


def shade(f, sun=(0.55, 0.7, 0.3)):
    s = np.array(sun) / np.linalg.norm(sun)
    L = f["lights"]
    direct = sum(max(s[i // 2] * (1 if i % 2 == 0 else -1), 0) * L[i] for i in range(6))
    sky = 0.25 * (L[0] + L[1] + L[4]) / 3 + 0.45 * L[2] + 0.1 * L[3]
    col = 0.055 * (direct[..., None] * np.array([3.4, 3.1, 2.7]) + sky[..., None] * np.array([1.0, 1.25, 1.6]))
    t = f["heat"][..., None]
    fire = np.concatenate([1.8 * t + 7 * t**2, 0.10 * t + 5.0 * t**3, 3.0 * t**5], -1) * 1.1
    a = f["alpha"][..., None]
    c = (col + fire) * a + np.array([0.16, 0.24, 0.34]) * (1 - a)
    c = c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14)
    return np.clip(c, 0, 1) ** (1 / 2.2)


def preview(folder):
    from PIL import Image
    for kind in KINDS:
        if (Path(folder) / f"{kind}.npz").exists():
            fs = cells_of(folder, kind)[0] + cells_of(folder, kind, True)[0]
            img = np.vstack([np.hstack([shade(f) for f in fs[r * 8:r * 8 + 8]]) for r in range(len(fs) // 8)])
            Image.fromarray((img * 255).astype(np.uint8)).save(Path(folder) / f"{kind}.png")


def pack(folder, out):
    """All the simulations in one sheet, 8 cells across: 4 rows for each from the side, then 2 for each from above, as `smoke.rs` of the engine reads it."""
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "textures"))
    import bc7
    size, small, table = CELL * 8, MOVE * 8, []
    rows = 6 * len(KINDS)
    light, heat = np.zeros((rows * CELL, size, 4), np.float32), np.zeros((rows * CELL, size, 4), np.float32)
    moves = np.full((rows * MOVE, small, 2), 128, np.uint8)
    for above in (False, True):
        for n, f in enumerate(f for kind in KINDS for f in cells_of(folder, kind, above)[0]):
            row, col = (4 * len(KINDS) if above else 0) + n // 8, n % 8
            cut = (slice(row * CELL, (row + 1) * CELL), slice(col * CELL, (col + 1) * CELL))
            L = f["lights"]
            light[cut] = np.stack([L[0], L[1], L[2], f["alpha"]], -1)
            heat[cut] = np.stack([L[3], L[4], L[5], f["heat"]], -1)
            most = np.maximum(np.abs(f["move"]).max((1, 2)), 1e-3)
            moves[row * MOVE:(row + 1) * MOVE, col * MOVE:(col + 1) * MOVE] = np.round(np.moveaxis(f["move"] / most[:, None, None], 0, -1) * 127 + 128)
            table.append([*f["win"], *most, float(above), 0])
    mips = 7  # down to 4 pixels a cell: less would mix the frames

    def picture(x):
        x = np.round(np.clip(x, 0, 1) * 255).astype(np.uint8)
        parts = []
        for _ in range(mips):
            # The encoder takes squares, and its blocks go row by row
            w = x.shape[1]
            parts += [bc7.encode(x[y:y + w]) for y in range(0, x.shape[0], w)]
            h = x.shape[0] // 2
            x = ((x.reshape(h, 2, w // 2, 2, 4).astype(np.uint32).sum((1, 3)) + 2) // 4).astype(np.uint8)
        return b"".join(parts)

    data = b"WSM2" + np.array([size, small, mips, rows], "<u4").tobytes() + np.array(table, "<f4").tobytes() + picture(light) + picture(heat) + moves.tobytes()
    Path(out).mkdir(parents=True, exist_ok=True)
    (Path(out) / "sheet.wsm").write_bytes(data)
    print(f"{len(data) / 1e6:.1f} MB")


if __name__ == "__main__":
    what, *rest = sys.argv[1:]
    if what == "simulate":
        Path(rest[1]).mkdir(parents=True, exist_ok=True)
        simulate(rest[0], rest[1], int(rest[2]) if len(rest) > 2 else 192)
    elif what == "preview":
        preview(rest[0])
    elif what == "pack":
        pack(rest[0], rest[1])
