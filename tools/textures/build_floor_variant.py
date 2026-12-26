#!/usr/bin/env python3
"""Build an opt-in CC0 oak or parquet floor texture only. No default pack changes."""
from pathlib import Path
import argparse
import hashlib
import struct
import numpy as np
from PIL import Image

N = 512
OAK_HASHES = {
    "diff": "2a1c07687b6dbb214c4b9213739c6d92d425f1f0fc8ab3ac157f105d78240789",
    "height": "5a81da4f2f5347159e43d3923a99799cf2414c853d34964a95656a0d7744062d",
    "normal": "452247f0d0d1b7fc7f8324ff3b6ed60bcc6de1405f4284eeb8d9bce90d4939c2",
    "rough": "061f1e1293251b2d28c76e3fac1ea9452b0e8648bb8f9b3728e09db386166e5c",
}
PARQUET_HASHES = {
    "diff": "3487144bf5c7d07a5bea07b2b3754420e583d1f3fe128ecf1df25111e50ecbbc",
    "height": "b386f1e60a91b5058ebec8b31dc10e84314b7a3648d4a434afa6101457843341",
    "normal": "4120ac8d1498132e2e631e71cdfb524f18f2835fb19f12c5b452a8432f3f8b3a",
    "rough": "6fd83a4c6b33f15fe4d4c8f5bd5b03b70215cef2ecba89cb55f300fdf03f989a",
}


def encode_bc3(rgba: np.ndarray) -> bytes:
    """Vectorized DXT5/BC3 encoder: 4x4 RGBA8 blocks -> 16 bytes/block (4:1 ratio)."""
    h, w, _ = rgba.shape
    assert h % 4 == 0 and w % 4 == 0
    bh, bw = h // 4, w // 4
    blocks = rgba.reshape(bh, 4, bw, 4, 4).transpose(0, 2, 1, 3, 4).reshape(-1, 16, 4)
    n = blocks.shape[0]

    # --- Alpha block (8 bytes): 8-value interpolation (a0 > a1) ---
    alpha = blocks[:, :, 3].astype(np.int32)
    a_max = alpha.max(axis=1)
    a_min = alpha.min(axis=1)
    # Ensure a0 >= a1; if equal, a0 == a1 -> all indices 0
    a0 = a_max.astype(np.uint8)
    a1 = a_min.astype(np.uint8)
    span = np.maximum(a_max - a_min, 1)[:, None]
    # Quantize to 0..7 along [a0..a1], where 0 -> a0, 1 -> a1, 2..7 -> interior
    # Map linear t in [0..7] where 0=a0 (max), 7=a1 (min):
    t = np.rint((a_max[:, None] - alpha) * 7.0 / span).astype(np.int32)
    t = np.clip(t, 0, 7)
    # BC3 index table when a0 > a1:
    # 0->a0, 1->a1, 2->(6a0+1a1)/7, 3->(5a0+2a1)/7, 4->(4a0+3a1)/7, 5->(3a0+4a1)/7, 6->(2a0+5a1)/7, 7->(1a0+6a1)/7
    lut_a = np.array([0, 2, 3, 4, 5, 6, 7, 1], dtype=np.uint64)
    a_idx = lut_a[t]
    a_idx = np.where((a_max == a_min)[:, None], np.uint64(0), a_idx)
    shifts = np.arange(16, dtype=np.uint64) * 3
    a_bits = np.bitwise_or.reduce(a_idx << shifts[None, :], axis=1)

    # --- Color block (8 bytes): RGB565 min/max bbox + 4-color interpolation ---
    rgb = blocks[:, :, :3].astype(np.int32)
    c_min = rgb.min(axis=1)
    c_max = rgb.max(axis=1)
    # Slight inset (1/16) reduces outlier error on noisy textures
    inset = (c_max - c_min) >> 4
    c_max = np.clip(c_max - inset, 0, 255)
    c_min = np.clip(c_min + inset, 0, 255)

    def to_565(c: np.ndarray) -> np.ndarray:
        r = ((c[:, 0] * 31 + 127) // 255) & 31
        g = ((c[:, 1] * 63 + 127) // 255) & 63
        b = ((c[:, 2] * 31 + 127) // 255) & 31
        return ((r << 11) | (g << 5) | b).astype(np.uint16)

    c0 = to_565(c_max)
    c1 = to_565(c_min)
    # Ensure c0 > c1 for 4-color mode (swap if c0 < c1)
    swap = c0 < c1
    c0_f = np.where(swap, c1, c0)
    c1_f = np.where(swap, c0, c1)

    def from_565(c: np.ndarray) -> np.ndarray:
        r = ((c >> 11) & 31).astype(np.int32)
        g = ((c >> 5) & 63).astype(np.int32)
        b = (c & 31).astype(np.int32)
        r = (r << 3) | (r >> 2)
        g = (g << 2) | (g >> 4)
        b = (b << 3) | (b >> 2)
        return np.stack([r, g, b], axis=-1)

    p0 = from_565(c0_f)
    p1 = from_565(c1_f)
    p2 = (2 * p0 + p1 + 1) // 3
    p3 = (p0 + 2 * p1 + 1) // 3
    palette = np.stack([p0, p1, p2, p3], axis=1)  # (N, 4, 3)

    # Nearest palette color per pixel (squared RGB distance)
    diff = rgb[:, :, None, :] - palette[:, None, :, :]
    dist = np.sum(diff * diff, axis=-1)  # (N, 16, 4)
    c_idx = np.argmin(dist, axis=-1).astype(np.uint32)
    c_idx = np.where((c0_f == c1_f)[:, None], np.uint32(0), c_idx)
    c_shifts = np.arange(16, dtype=np.uint32) * 2
    c_bits = np.bitwise_or.reduce(c_idx << c_shifts[None, :], axis=1)

    out = np.empty((n, 16), dtype=np.uint8)
    out[:, 0] = a0
    out[:, 1] = a1
    for i in range(6):
        out[:, 2 + i] = ((a_bits >> np.uint64(i * 8)) & np.uint64(0xFF)).astype(np.uint8)
    out[:, 8] = (c0_f & 0xFF).astype(np.uint8)
    out[:, 9] = (c0_f >> 8).astype(np.uint8)
    out[:, 10] = (c1_f & 0xFF).astype(np.uint8)
    out[:, 11] = (c1_f >> 8).astype(np.uint8)
    for i in range(4):
        out[:, 12 + i] = ((c_bits >> np.uint32(i * 8)) & np.uint32(0xFF)).astype(np.uint8)
    return out.tobytes()

def build(root: Path, variant: str) -> bytes:
    hashes = {"oak": OAK_HASHES, "parquet": PARQUET_HASHES}[variant]
    prefix = "oak-" if variant == "oak" else ""
    def read(kind):
        p = root / f"{prefix}{kind}.jpg"
        if hashlib.sha256(p.read_bytes()).hexdigest() != hashes[kind]:
            raise ValueError(f"Unexpected source bytes: {p}")
        with Image.open(p) as im:
            return np.asarray(im.convert("RGB"), dtype="f8") / 255

    def resize(a):
        return np.asarray(Image.fromarray(a.astype("f4"), mode="F").resize(
            (N, N), Image.Resampling.LANCZOS), dtype="f8")

    def rgba(x):
        return np.rint(np.clip(x, 0, 1) * 255).astype("u1")

    srgb = read("diff")
    source_linear = np.where(srgb <= .04045, srgb / 12.92,
                             ((srgb + .055) / 1.055) ** 2.4)
    lin = np.stack([resize(source_linear[..., i]) for i in range(3)], axis=2).clip(0, 1)
    r = resize(read("rough")[..., 0])
    h = resize(read("height")[..., 0])
    nm = read("normal") * 2 - 1
    normal = np.stack([resize(nm[..., i]) for i in range(3)], axis=2)
    normal /= np.maximum(np.linalg.norm(normal, axis=2, keepdims=True), 1e-20)
    normal[..., 1] *= -1  # source OpenGL vs renderer image-row convention
    lum = lin @ np.array([.2126, .7152, .0722])
    rel = lum / lum.mean()
    rel_rgb = lin / np.maximum(lin.mean((0, 1)), 1e-8)
    mod = np.clip(1 + .72 * (rel[..., None] - 1) + .12 * (rel_rgb - rel[..., None]), .35, 1.75)
    lo, hi = np.percentile(h, [2, 98])
    height = .5 + .045 * (np.clip((h - lo) / (hi - lo), 0, 1) - .5)
    rough = np.clip(r, .32, .81)
    ar = rgba(np.concatenate((mod * .5, rough[..., None]), 2))
    nh = rgba(np.stack([normal[..., 0] * .5 + .5, normal[..., 1] * .5 + .5,
                       np.ones_like(h), height], 2))
    return struct.pack("<4sHHII", b"WTX1", N, 1, 1, 0) + struct.pack("<B3x", 2) + encode_bc3(ar) + encode_bc3(nh)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("variant", choices=("oak", "parquet"))
    p.add_argument("source_dir", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    data = build(args.source_dir, args.variant)
    with args.output.open("xb") as f:
        f.write(data)
