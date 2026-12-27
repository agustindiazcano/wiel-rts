"""BC7 encoder for WTX2 packs: 4x4 RGBA8 pixels in 16 bytes, in modes 5 and 6.

Wiel Engine reads modes 4, 5 and 6 (`src/bc7.rs`). In 6 the four channels change together; in 5 one of
them goes on its own, and `rotation` says which.
"""

from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor

import numpy as np

WEIGHTS = {2: np.array([0, 21, 43, 64]), 4: np.array([0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64])}
# Channels that go together for each rotation, and the one that does not.
ROTATIONS = [((0, 1, 2), 3), ((3, 1, 2), 0), ((0, 3, 2), 1), ((0, 1, 3), 2)]
CHUNK = 4096


def _quantize(v: np.ndarray, bits: int, low_bit: bool) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Stored value, last bit and what is read back, of ends in 0..255."""
    most = (1 << bits) - 1
    if low_bit:
        stored = np.stack([np.clip(np.floor((v - p) / 2 + 0.5), 0, most) for p in (0, 1)])
        read = stored * 2 + np.array([0, 1])[:, None, None]
        low = ((read - v) ** 2).sum(-1).argmin(0)
        row = np.arange(len(v))
        return stored[low, row].astype(np.int64), low, read[low, row]
    stored = np.clip(np.floor(v * most / 255 + 0.5), 0, most).astype(np.int64)
    read = stored if bits == 8 else (stored << (8 - bits)) | (stored >> (2 * bits - 8))
    return stored, np.zeros(len(v), np.int64), read


def _fit(x: np.ndarray, bits: int, low_bit: bool, index_bits: int) -> dict[str, np.ndarray]:
    """Best line through the pixels `x` (blocks, 16, channels) that these bits can store."""
    weights = WEIGHTS[index_bits]
    best: dict[str, np.ndarray] = {}

    def consider(a: np.ndarray, b: np.ndarray) -> None:
        (ea, la, ra), (eb, lb, rb) = (_quantize(np.clip(e, 0, 255), bits, low_bit) for e in (a, b))
        # The step closest to where the pixel falls along the line.
        d = (rb - ra).astype(np.float32)
        length = (d * d).sum(1)
        along = np.einsum("bni,bi->bn", x - ra[:, None].astype(np.float32), d) / np.maximum(length, 1e-6)[:, None]
        index = np.clip(np.rint(along * (len(weights) - 1)), 0, len(weights) - 1).astype(np.int64)
        w = weights[index][..., None]
        read = ((64 - w) * ra[:, None].astype(np.int64) + w * rb[:, None].astype(np.int64) + 32) >> 6
        error = ((x - read) ** 2).sum((1, 2))
        new = {"a": ea, "b": eb, "la": la, "lb": lb, "index": index, "error": error}
        if not best:
            best.update(new)
            return
        better = error < best["error"]
        for key, value in new.items():
            best[key] = np.where(better.reshape(-1, *[1] * (value.ndim - 1)), value, best[key])

    mean = x.mean(1)
    centered = x - mean[:, None]
    axis = np.linalg.eigh(np.einsum("bni,bnj->bij", centered, centered))[1][:, :, -1]
    along = np.einsum("bni,bi->bn", centered, axis)
    consider(mean + along.min(1)[:, None] * axis, mean + along.max(1)[:, None] * axis)
    for _ in range(2):  # least squares over the steps that each pixel uses now
        w = weights[best["index"]] / 64.0
        u = 1 - w
        aa, bb, ab = (u * u).sum(1), (w * w).sum(1), (u * w).sum(1)
        det = aa * bb - ab * ab
        ok = (det > 1e-6)[:, None]
        det = np.where(ok[:, 0], det, 1.0)[:, None]
        ax, bx = np.einsum("bn,bni->bi", u, x), np.einsum("bn,bni->bi", w, x)
        consider(np.where(ok, (bb[:, None] * ax - ab[:, None] * bx) / det, mean),
                 np.where(ok, (aa[:, None] * bx - ab[:, None] * ax) / det, mean))
    # The first index is stored without its high bit: turns the line around where that bit is 1.
    last = (1 << index_bits) - 1
    turn = best["index"][:, 0] > last // 2
    wide = turn[:, None]
    best["a"], best["b"] = np.where(wide, best["b"], best["a"]), np.where(wide, best["a"], best["b"])
    best["la"], best["lb"] = np.where(turn, best["lb"], best["la"]), np.where(turn, best["la"], best["lb"])
    best["index"] = np.where(wide, last - best["index"], best["index"])
    return best


class _Bits:
    """Fields of every block at once, from the lowest bit up."""

    def __init__(self, blocks: int) -> None:
        self.bits = np.zeros((blocks, 128), np.uint8)
        self.at = 0

    def put(self, value: np.ndarray | int, count: int) -> None:
        value = np.broadcast_to(np.asarray(value, np.int64), len(self.bits))
        for i in range(count):
            self.bits[:, self.at + i] = (value >> i) & 1
        self.at += count

    def put_index(self, index: np.ndarray, count: int) -> None:
        for i in range(16):
            self.put(index[:, i], count - (i == 0))

    def bytes(self) -> np.ndarray:
        assert self.at == 128
        return np.packbits(self.bits, axis=1, bitorder="little")


def _blocks(x: np.ndarray) -> np.ndarray:
    whole = _fit(x, 7, True, 4)
    out = _Bits(len(x))
    out.put(1 << 6, 7)
    for c in range(4):
        out.put(whole["a"][:, c], 7)
        out.put(whole["b"][:, c], 7)
    out.put(whole["la"], 1)
    out.put(whole["lb"], 1)
    out.put_index(whole["index"], 4)
    best, error = out.bytes(), whole["error"]
    for rotation, (together, alone) in enumerate(ROTATIONS):
        color, single = _fit(x[:, :, together], 7, False, 2), _fit(x[:, :, [alone]], 8, False, 2)
        out = _Bits(len(x))
        out.put(1 << 5, 6)
        out.put(rotation, 2)
        for c in range(3):
            out.put(color["a"][:, c], 7)
            out.put(color["b"][:, c], 7)
        out.put(single["a"][:, 0], 8)
        out.put(single["b"][:, 0], 8)
        out.put_index(color["index"], 2)
        out.put_index(single["index"], 2)
        total = color["error"] + single["error"]
        better = total < error
        best, error = np.where(better[:, None], out.bytes(), best), np.where(better, total, error)
    return best


def encode(rgba: np.ndarray) -> bytes:
    """Blocks of a square RGBA8 image. Its last pixels are repeated when it does not fill a block."""
    side = -(-rgba.shape[0] // 4) * 4
    rgba = np.pad(rgba, ((0, side - rgba.shape[0]), (0, side - rgba.shape[1]), (0, 0)), mode="edge")
    x = rgba.reshape(side // 4, 4, side // 4, 4, 4).transpose(0, 2, 1, 3, 4).reshape(-1, 16, 4).astype(np.float32)
    with ThreadPoolExecutor() as pool:  # numpy lets the other threads run
        return b"".join(b.tobytes() for b in pool.map(_blocks, (x[i:i + CHUNK] for i in range(0, len(x), CHUNK))))


def encode_mips(rgba: np.ndarray) -> bytes:
    """The image and every box-filtered mip down to 1 pixel, one after the other."""
    out = [encode(rgba)]
    while rgba.shape[0] > 1:
        half = rgba.shape[0] // 2
        rgba = ((rgba.reshape(half, 2, half, 2, 4).astype(np.uint32).sum((1, 3)) + 2) // 4).astype(np.uint8)
        out.append(encode(rgba))
    return b"".join(out)
