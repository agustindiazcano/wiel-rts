"""Layers made from a chosen patch of a scan, for scans that do not work as a whole tile.

The scan is pinned by hash. The patch is made periodic, its large stains are flattened (they are what
gives a repeated tile away) and its color becomes a neutral modulation around 0.5, in linear light.
The plaster and floor recipes, the periodic step and the BC3 refinement come from Lucas Diaz Cano's
studies (pull requests #54 and #57).
"""

from __future__ import annotations

from dataclasses import dataclass
import hashlib
import pathlib

import numpy as np
from PIL import Image

TEX_SIZE = 512
LUMA = np.array([0.2126, 0.7152, 0.0722])
FLATTEN_SIGMA = 24.0


@dataclass(frozen=True)
class Scan:
    resolution: str
    sha256: dict[str, str]
    # x, y and side of the patch in pixels of the scan; None uses all of it.
    patch: tuple[int, int, int] | None
    # How much of the brightness and of the hue of the scan stays in the modulation.
    contrast: float
    chroma: float
    # How much of the large stains (color) and folds (normals) is removed, 0 to 1.
    flatten: float
    flatten_folds: float
    relief: float
    rough_range: tuple[float, float]
    # Height kept around 0.5, for the parallax; None leaves the scan as it is.
    height_span: float | None = None


SCANS = {
    # Long oak boards. The scan is varnished: it is kept rougher because crates and fences use this layer too.
    # The relief stays almost flat: more of it makes the floor swim with parallax.
    2: Scan(
        resolution="1k",
        sha256={
            "diffuse": "2a1c07687b6dbb214c4b9213739c6d92d425f1f0fc8ab3ac157f105d78240789",
            "rough": "061f1e1293251b2d28c76e3fac1ea9452b0e8648bb8f9b3728e09db386166e5c",
            "nor_gl": "452247f0d0d1b7fc7f8324ff3b6ed60bcc6de1405f4284eeb8d9bce90d4939c2",
            "disp": "5a81da4f2f5347159e43d3923a99799cf2414c853d34964a95656a0d7744062d",
        },
        patch=None,
        contrast=0.72,
        chroma=0.12,
        flatten=0.0,
        flatten_folds=0.0,
        relief=1.0,
        rough_range=(0.55, 0.85),
        height_span=0.045,
    ),
    # A quarter of a meter of a plastered wall, which is what a tile covers.
    4: Scan(
        resolution="2k",
        sha256={
            "diffuse": "0ca5245ba70777d3e41ff4566c9f8d363855461891802c55cb7dc0f6f85f084e",
            "rough": "a3dc1911f6e25d88fdb0031fe0cfb602eec5496084c508774c60691bed087417",
            "nor_gl": "083579b03a8f31ec1886512e5972f3b893610bf26a2098f97910e0f46745cdc9",
            "disp": "7a477010377e267bbf3c650037f0659c9b5b0c7860f8056e0145600145ef66fc",
        },
        patch=(1536, 1536, 512),
        contrast=0.34,
        chroma=0.11,
        flatten=0.70,
        flatten_folds=0.0,
        relief=0.65,
        rough_range=(0.55, 0.98),
    ),
    # The whole scan has the two sewn seams of a pair of jeans, a grid when repeated 7 times per meter.
    15: Scan(
        resolution="2k",
        sha256={
            "diffuse": "164fdc3adbae7eab65171b05fb43aac5e3945615cb905b37b48049b2630c56d2",
            "rough": "883d2767fb6e97b956eebf8137de75d8f2470a3a2d0e98be620bdd3e727f20fd",
            "nor_gl": "832028890fa552e6ee758d8c63f09fccf5de01d83032affac404ddd3fa214d20",
            "disp": "f024a2bf348aacafa3793e6175cb9f26fba4411bea3f6f00b063bc200227c603",
        },
        patch=(1184, 1376, 640),
        contrast=0.22,
        chroma=0.03,
        flatten=0.90,
        flatten_folds=1.0,
        relief=0.50,
        rough_range=(0.78, 0.94),
    ),
}


def periodic_plus_smooth(u: np.ndarray) -> np.ndarray:
    """Periodic part of an image (Moisan 2011, doi:10.1007/s10851-010-0227-1): the edges meet when it repeats."""
    h, w = u.shape[:2]
    v = np.zeros_like(u)
    v[0] = u[-1] - u[0]
    v[-1] = u[0] - u[-1]
    v[:, 0] += u[:, -1] - u[:, 0]
    v[:, -1] += u[:, 0] - u[:, -1]
    den = 2 * np.cos(2 * np.pi * np.arange(h) / h)[:, None] + 2 * np.cos(2 * np.pi * np.arange(w) / w)[None, :] - 4
    den[0, 0] = 1
    if u.ndim == 3:
        den = den[..., None]
    s = np.fft.fft2(v, axes=(0, 1)) / den
    s[0, 0] = 0
    return u - np.fft.ifft2(s, axes=(0, 1)).real


def flatten(u: np.ndarray, amount: float) -> np.ndarray:
    """Removes that much of what changes slowly over a periodic image, and keeps its mean."""
    fy, fx = np.fft.fftfreq(u.shape[0]), np.fft.fftfreq(u.shape[1])
    sigma = FLATTEN_SIGMA * u.shape[0] / 512
    blur = np.exp(-2 * (np.pi * sigma) ** 2 * (fy[:, None] ** 2 + fx[None, :] ** 2))
    if u.ndim == 3:
        blur = blur[..., None]
    slow = np.fft.ifft2(np.fft.fft2(u, axes=(0, 1)) * blur, axes=(0, 1)).real
    return u - amount * (slow - u.mean((0, 1), keepdims=True))


def build(layer_id: int, folder: pathlib.Path, tex_size: int = TEX_SIZE) -> tuple[np.ndarray, np.ndarray]:
    """RGBA8 images of a layer: modulation + roughness, and normal XY + AO + height."""
    scan = SCANS[layer_id]

    def read(role: str) -> np.ndarray:
        path = folder / f"{role}.jpg"
        if hashlib.sha256(path.read_bytes()).hexdigest() != scan.sha256[role]:
            raise ValueError(f"{path} is not the pinned scan: delete it and run fetch_cc0.py again")
        with Image.open(path) as im:
            return np.asarray(im.convert("RGB"), dtype=np.float64) / 255.0

    def patch(a: np.ndarray) -> np.ndarray:
        if scan.patch:
            x, y, side = scan.patch
            a = a[y:y + side, x:x + side]
        if a.shape[0] != tex_size:
            size = (tex_size, tex_size)
            planes = np.moveaxis(np.atleast_3d(a), 2, 0).astype(np.float32)
            small = [np.asarray(Image.fromarray(p).resize(size, Image.Resampling.LANCZOS)) for p in planes]
            a = np.stack(small, axis=2).astype(np.float64).reshape(*size, *a.shape[2:])
        return periodic_plus_smooth(a) if scan.patch else a

    srgb = read("diffuse")
    rgb = patch(np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4))
    rgb = flatten(rgb, scan.flatten)
    luma = rgb @ LUMA
    rel = (luma / luma.mean())[..., None]
    tint = rgb / rgb.mean((0, 1))
    modulation = np.clip(1 + scan.contrast * (rel - 1) + scan.chroma * (tint - rel), 0.35, 1.75)
    rough = np.clip(patch(read("rough")[..., 0]), *scan.rough_range)

    n = read("nor_gl") * 2 - 1
    slopes = n[..., :2] / np.maximum(n[..., 2:], 0.05)
    slopes[..., 1] *= -1  # OpenGL normals point up the image; the rows of the engine go down
    slopes = flatten(patch(slopes), scan.flatten_folds) * scan.relief
    if scan.flatten_folds:
        slopes -= slopes.mean((0, 1)) * scan.flatten_folds  # a leaning scan would tilt the light of the whole surface
    length = np.sqrt((slopes ** 2).sum(axis=2, keepdims=True) + 1)
    normal = slopes / length * 0.5 + 0.5
    height = np.clip(patch(read("disp")[..., 0]), 0, 1)
    if scan.height_span is not None:
        low, high = np.percentile(height, [2, 98])
        height = 0.5 + scan.height_span * (np.clip((height - low) / (high - low), 0, 1) - 0.5)

    def rgba8(*planes: np.ndarray) -> np.ndarray:
        return np.rint(np.clip(np.dstack(planes), 0, 1) * 255).astype(np.uint8)

    return rgba8(modulation * 0.5, rough), rgba8(normal, np.ones_like(height), height)


def _unpack565(c: np.ndarray) -> np.ndarray:
    r, g, b = (c >> 11) & 31, (c >> 5) & 63, c & 31
    return np.stack([(r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2)], axis=1).astype(np.int32)


def _pack565(a: np.ndarray) -> np.ndarray:
    z = np.floor(np.clip(a, 0, 255) * np.array([31, 63, 31]) / 255 + 0.5).astype(np.uint32)
    return (z[:, 0] << 11) | (z[:, 1] << 5) | z[:, 2]


def _palette(c0: np.ndarray, c1: np.ndarray) -> np.ndarray:
    a, b = _unpack565(c0), _unpack565(c1)
    return np.stack([a, b, (2 * a + b + 1) // 3, (a + 2 * b + 1) // 3], axis=1)


def refine_bc3(rgba: np.ndarray, encoded: bytes) -> bytes:
    """Better color endpoints for blocks already encoded. A block only changes when its error goes down."""
    h, w, _ = rgba.shape
    x = rgba.reshape(h // 4, 4, w // 4, 4, 4).transpose(0, 2, 1, 3, 4).reshape(-1, 16, 4)[..., :3].astype(np.int32)
    out = np.frombuffer(encoded, np.uint8).reshape(-1, 16).copy()
    row = np.arange(len(x))[:, None]
    c0 = out[:, 8].astype(np.uint32) | (out[:, 9].astype(np.uint32) << 8)
    c1 = out[:, 10].astype(np.uint32) | (out[:, 11].astype(np.uint32) << 8)
    shifts = 2 * np.arange(16, dtype=np.uint32)
    bits = sum(out[:, 12 + i].astype(np.uint32) << (8 * i) for i in range(4))
    index = ((bits[:, None] >> shifts) & 3).astype(np.int32)
    best = ((_palette(c0, c1)[row, index] - x) ** 2).sum((1, 2))

    def consider(a: np.ndarray, b: np.ndarray) -> None:
        nonlocal c0, c1, index, best
        q0, q1 = _pack565(a), _pack565(b)
        q0, q1 = np.maximum(q0, q1), np.minimum(q0, q1)
        palette = _palette(q0, q1)
        near = ((x[:, :, None] - palette[:, None]) ** 2).sum(-1).argmin(2)
        near[q0 == q1] = 0
        error = ((palette[row, near] - x) ** 2).sum((1, 2))
        better = error < best
        c0, c1 = np.where(better, q0, c0), np.where(better, q1, c1)
        index, best = np.where(better[:, None], near, index), np.where(better, error, best)

    mean = x.mean(1)
    centered = x - mean[:, None]
    axis = np.linalg.eigh(np.einsum("bni,bnj->bij", centered, centered))[1][:, :, -1]
    along = np.einsum("bni,bi->bn", centered, axis)
    consider(x.max(1), x.min(1))
    consider(mean + along.max(1)[:, None] * axis, mean + along.min(1)[:, None] * axis)
    consider(mean, mean)
    weights = np.array([1.0, 0.0, 2 / 3, 1 / 3])
    for _ in range(4):  # least squares over the colors that each pixel uses now
        a = weights[index]
        b = 1 - a
        aa, bb, ab = (a * a).sum(1), (b * b).sum(1), (a * b).sum(1)
        det = aa * bb - ab * ab
        ok = (det > 1e-10)[:, None]
        det = np.where(ok[:, 0], det, 1.0)[:, None]
        ax, bx = np.einsum("bn,bni->bi", a, x), np.einsum("bn,bni->bi", b, x)
        consider(np.where(ok, (bb[:, None] * ax - ab[:, None] * bx) / det, mean),
                 np.where(ok, (aa[:, None] * bx - ab[:, None] * ax) / det, mean))

    bits = np.bitwise_or.reduce(index.astype(np.uint32) << shifts, axis=1)
    out[:, 8], out[:, 9], out[:, 10], out[:, 11] = c0 & 255, c0 >> 8, c1 & 255, c1 >> 8
    for i in range(4):
        out[:, 12 + i] = (bits >> (8 * i)) & 255
    return out.tobytes()
