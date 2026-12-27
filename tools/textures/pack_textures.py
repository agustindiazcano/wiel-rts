#!/usr/bin/env python3
"""Pack Poly Haven CC0 maps (and optional Nano Banana overrides) into assets/textures/hd_pack.wtx.

Output format WTX1 (little-endian):
  [0..4]   b"WTX1"
  [4..6]   tex_size: u16 (512)
  [6..8]   layer_count: u16
  [8..12]  flags: u32 (bit 0 = DXT5/BC3 4x4 block compressed)
  [12..16] reserved: u32 (0)
  For each layer:
    layer_id: u8, pad: [u8; 3]
    ar_blocks: (tex_size/4)^2 * 16 bytes  (albedo modulation centered at 0.5 + roughness)
    nh_blocks: (tex_size/4)^2 * 16 bytes  (tangent normal XY + cavity AO + height)

`--layers 15` replaces only those layers and leaves the bytes of the others as they are.

`--wtx2 1024 OUT` writes a WTX2 pack to OUT instead, of 512, 1024 or 2048 pixels, and leaves hd_pack.wtx alone.
It has the same header with b"WTX2" and flags = 2, and each slice is BC7 (modes 5 and 6) with every mip down
to 1 pixel, which the GPU reads as it is. The scans have to be downloaded: a pack is never made from another.
"""

from __future__ import annotations

import argparse
import pathlib
import struct
import sys
import numpy as np
from PIL import Image

import bc7
import scans

ROOT = pathlib.Path(__file__).resolve().parent
REPO = ROOT.parent.parent
RAW_PH = ROOT / "raw" / "polyhaven"
RAW_BANANA = ROOT / "raw" / "banana"
OUT_WTX = REPO / "assets" / "textures" / "hd_pack.wtx"
OUT_SOURCES = REPO / "assets" / "textures" / "SOURCES.md"

TEX_SIZE = 512

# (layer_id, name, polyhaven_id, albedo_contrast, rough_range, normal_strength, invert_height)
LAYERS = [
    (0, "terrain", "dirt_floor", 0.55, (0.72, 0.96), 2.8, False),
    (1, "stone", "brick_wall_001", 0.65, (0.68, 0.94), 4.0, False),
    (2, "wood", "wood_floor", 0.60, (0.60, 0.88), 3.6, False),
    (3, "cloth", "hessian_230", 0.50, (0.82, 0.96), 1.6, False),
    (4, "plain", "white_plaster_02", 0.25, (0.45, 0.72), 0.5, False),
    (5, "paint", "metal_plate_02", 0.45, (0.28, 0.65), 2.0, False),
    (6, "concrete", "brushed_concrete", 0.50, (0.68, 0.92), 3.2, False),
    (7, "foliage", "leafy_grass", 0.55, (0.52, 0.84), 1.6, False),
    (8, "resin", "coral_mud_01", 0.65, (0.22, 0.48), 5.0, False),
    (9, "skin", "leather_white", 0.35, (0.48, 0.74), 1.2, False),
    (10, "gunmetal", "metal_plate", 0.40, (0.22, 0.48), 0.8, False),
    (11, "bark", "bark_brown_01", 0.65, (0.76, 0.96), 4.8, False),
    (12, "rock", "cliff_side", 0.65, (0.68, 0.95), 4.0, False),
    (13, "camo", "waffle_pique_cotton", 0.45, (0.78, 0.94), 1.3, False),
    (14, "chitin", "brown_leather", 0.55, (0.16, 0.40), 3.2, False),
    (15, "twill", "denim_fabric", 0.35, (0.78, 0.94), 0.9, False),
    (16, "molded", "rubberized_track", 0.30, (0.42, 0.64), 0.8, False),
    (17, "anodized", "blue_metal_plate", 0.25, (0.26, 0.46), 0.5, False),
]


def load_rgb(path: pathlib.Path, size: int) -> np.ndarray:
    img = Image.open(path).convert("RGB").resize((size, size), Image.Resampling.LANCZOS)
    return np.asarray(img, dtype=np.float32) / 255.0


def load_gray(path: pathlib.Path, size: int) -> np.ndarray:
    img = Image.open(path).convert("L").resize((size, size), Image.Resampling.LANCZOS)
    return np.asarray(img, dtype=np.float32) / 255.0


def find_map(folder: pathlib.Path, stem: str) -> pathlib.Path | None:
    for ext in ("png", "jpg", "jpeg"):
        p = folder / f"{stem}.{ext}"
        if p.exists():
            return p
    return None


def make_neutral_albedo(rgb: np.ndarray, contrast: float) -> np.ndarray:
    """Convert a colored texture into neutral 0.5-centered albedo modulation.

    In Wiel Engine shaders: final_albedo = vertex_color * tex.rgb * 2.0.
    Keeping the mean around 0.5 preserves every map's and vehicle's vertex colors
    while injecting crisp photographic micro-detail.
    """
    lum = 0.299 * rgb[..., 0] + 0.587 * rgb[..., 1] + 0.114 * rgb[..., 2]
    mean = float(np.mean(lum))
    std = max(float(np.std(lum)), 1e-4)
    # Subtle 15% chroma retention around neutral gray so surfaces don't look sterile
    chroma = rgb - lum[..., None]
    norm_lum = 0.5 + ((lum - mean) / (std * 2.5)) * (0.42 * contrast)
    out = norm_lum[..., None] + chroma * (0.12 * contrast)
    return np.clip(out, 0.12, 0.88)


def sobel_normals_and_ao(height: np.ndarray, strength: float) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Tileable 3x3 Sobel normal + two-radius cavity AO matching wiel-engine/src/textures.rs."""
    # The same relief at any size: the slope per pixel goes down as they get smaller.
    scale = height.shape[0] // TEX_SIZE
    strength *= scale
    xm = np.roll(height, 1, axis=1)
    xp = np.roll(height, -1, axis=1)
    ym = np.roll(height, 1, axis=0)
    yp = np.roll(height, -1, axis=0)

    xm_ym = np.roll(xm, 1, axis=0)
    xp_ym = np.roll(xp, 1, axis=0)
    xm_yp = np.roll(xm, -1, axis=0)
    xp_yp = np.roll(xp, -1, axis=0)

    dhdx = (xp_ym + 2.0 * xp + xp_yp) - (xm_ym + 2.0 * xm + xm_yp)
    dhdy = (xm_yp + 2.0 * yp + xp_yp) - (xm_ym + 2.0 * ym + xp_ym)
    nx = -dhdx * strength
    ny = -dhdy * strength
    inv_len = 1.0 / np.sqrt(nx * nx + ny * ny + 1.0)
    nx_u = np.clip(nx * inv_len * 0.5 + 0.5, 0.0, 1.0)
    ny_u = np.clip(ny * inv_len * 0.5 + 0.5, 0.0, 1.0)

    avg = np.zeros_like(height)
    for r in (4 * scale, 10 * scale):
        avg += (
            np.roll(height, -r, axis=1) + np.roll(height, r, axis=1)
            + np.roll(height, -r, axis=0) + np.roll(height, r, axis=0)
            + np.roll(np.roll(height, -r, axis=1), -r, axis=0)
            + np.roll(np.roll(height, r, axis=1), r, axis=0)
            + np.roll(np.roll(height, -r, axis=1), r, axis=0)
            + np.roll(np.roll(height, r, axis=1), -r, axis=0)
        )
    ao = np.clip(1.0 - np.maximum(avg / 16.0 - height, 0.0) * 1.9, 0.25, 1.0)
    return nx_u, ny_u, ao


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
        r = (c[:, 0] >> 3) & 31
        g = (c[:, 1] >> 2) & 63
        b = (c[:, 2] >> 3) & 31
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


def layer_images(
    layer_id: int,
    name: str,
    ph_id: str,
    contrast: float,
    rough_range: tuple[float, float],
    normal_strength: float,
    invert_height: bool,
    size: int = TEX_SIZE,
) -> tuple[np.ndarray, np.ndarray, str]:
    """RGBA8 albedo + roughness and normal + AO + height of a layer, and its source."""
    banana_path = RAW_BANANA / f"{name}.png"
    ph_dir = RAW_PH / f"{layer_id:02d}_{name}"

    if layer_id in scans.SCANS and not banana_path.exists():
        ar, nh = scans.build(layer_id, ph_dir, size)
        source_note = f"Poly Haven CC0 (`{ph_id}`, patch and recipe in `tools/textures/scans.py`)"
        return ar, nh, source_note

    if banana_path.exists():
        rgb = load_rgb(banana_path, size)
        source_note = f"Nano Banana Pro (`raw/banana/{name}.png`)"
        height = 0.299 * rgb[..., 0] + 0.587 * rgb[..., 1] + 0.114 * rgb[..., 2]
        if invert_height:
            height = 1.0 - height
        nx, ny, ao = sobel_normals_and_ao(height, normal_strength)
        r_lo, r_hi = rough_range
        rough = np.clip(r_lo + (1.0 - height) * (r_hi - r_lo), 0.05, 0.98)
    else:
        diff_p = find_map(ph_dir, "diffuse")
        if not diff_p:
            raise FileNotFoundError(f"Missing diffuse map for layer {layer_id} ({name}) in {ph_dir}")
        rgb = load_rgb(diff_p, size)
        source_note = f"Poly Haven CC0 (`{ph_id}`)"

        disp_p = find_map(ph_dir, "disp")
        if disp_p:
            height = load_gray(disp_p, size)
        else:
            height = 0.299 * rgb[..., 0] + 0.587 * rgb[..., 1] + 0.114 * rgb[..., 2]
        if invert_height:
            height = 1.0 - height

        nor_p = find_map(ph_dir, "nor_gl")
        _, _, ao_calc = sobel_normals_and_ao(height, normal_strength)
        if nor_p:
            nor_rgb = load_rgb(nor_p, size)
            nx = nor_rgb[..., 0]
            ny = nor_rgb[..., 1]
        else:
            nx, ny, _ = sobel_normals_and_ao(height, normal_strength)

        ao_p = find_map(ph_dir, "ao")
        ao = np.clip(load_gray(ao_p, size), 0.25, 1.0) if ao_p else ao_calc

        rough_p = find_map(ph_dir, "rough")
        r_lo, r_hi = rough_range
        if rough_p:
            raw_r = load_gray(rough_p, size)
            rough = np.clip(r_lo + raw_r * (r_hi - r_lo), 0.05, 0.98)
        else:
            rough = np.clip(r_lo + (1.0 - height) * (r_hi - r_lo), 0.05, 0.98)

    albedo = make_neutral_albedo(rgb, contrast)
    # Bake partial cavity AO into albedo so TOASTER (1 fetch) sees crevices too
    ao_bake = 0.55 + 0.45 * ao
    albedo = np.clip(albedo * ao_bake[..., None], 0.05, 0.95)

    ar = np.empty((size, size, 4), dtype=np.uint8)
    ar[..., :3] = np.rint(albedo * 255.0).astype(np.uint8)
    ar[..., 3] = np.rint(rough * 255.0).astype(np.uint8)

    nh = np.empty((size, size, 4), dtype=np.uint8)
    nh[..., 0] = np.rint(nx * 255.0).astype(np.uint8)
    nh[..., 1] = np.rint(ny * 255.0).astype(np.uint8)
    nh[..., 2] = np.rint(ao * 255.0).astype(np.uint8)
    nh[..., 3] = np.rint(height * 255.0).astype(np.uint8)

    return ar, nh, source_note


def pack_wtx2(size: int, out: pathlib.Path) -> None:
    blob = struct.pack("<4sHHII", b"WTX2", size, len(LAYERS), 2, 0)
    for layer in LAYERS:
        ar, nh, note = layer_images(*layer, size)
        blob += struct.pack("<BBBB", layer[0], 0, 0, 0) + bc7.encode_mips(ar) + bc7.encode_mips(nh)
        print(f"Packed [{layer[0]:02d}] {layer[1]:10s} ({note})")
    out.write_bytes(blob)
    print(f"\nWrote {out} ({len(blob) / (1024 * 1024):.2f} MB, {len(LAYERS)} layers of {size})")


def read_pack() -> tuple[dict[int, bytes], dict[int, str]]:
    """Layers and rows of SOURCES.md of the pack that is already there."""
    blob = OUT_WTX.read_bytes()
    entry = 4 + 2 * TEX_SIZE * TEX_SIZE
    if blob[:4] != b"WTX1" or len(blob) != 16 + entry * len(LAYERS):
        raise ValueError(f"{OUT_WTX} is not a pack of {len(LAYERS)} layers: pack all of them")
    layers = {blob[i]: blob[i:i + entry] for i in range(16, len(blob), entry)}
    rows = [line for line in OUT_SOURCES.read_text(encoding="utf-8").splitlines() if line.startswith("| ")]
    return layers, {int(row.split("|")[1]): row for row in rows if row.split("|")[1].strip().isdigit()}


def main() -> int:
    parser = argparse.ArgumentParser(description="Pack the HD material layers.")
    parser.add_argument("--layers", type=int, nargs="+", choices=[layer[0] for layer in LAYERS], help="replace only these")
    parser.add_argument("--wtx2", nargs=2, metavar=("SIZE", "OUT"), help="write a BC7 pack of 512, 1024 or 2048 pixels")
    args = parser.parse_args()
    if args.wtx2:
        if args.layers or args.wtx2[0] not in ("512", "1024", "2048"):
            parser.error("--wtx2 packs every layer, with 512, 1024 or 2048 pixels")
        pack_wtx2(int(args.wtx2[0]), pathlib.Path(args.wtx2[1]))
        return 0
    wanted = args.layers

    OUT_WTX.parent.mkdir(parents=True, exist_ok=True)
    layers, rows = read_pack() if wanted else ({}, {})
    for layer_id, name, ph_id, contrast, rough_range, normal_strength, invert_height in LAYERS:
        if wanted and layer_id not in wanted:
            continue
        ar, nh, note = layer_images(layer_id, name, ph_id, contrast, rough_range, normal_strength, invert_height)
        ar_bc3, nh_bc3 = encode_bc3(ar), encode_bc3(nh)
        if layer_id in scans.SCANS and "scans.py" in note:
            ar_bc3, nh_bc3 = scans.refine_bc3(ar, ar_bc3), scans.refine_bc3(nh, nh_bc3)
        layers[layer_id] = struct.pack("<BBBB", layer_id, 0, 0, 0) + ar_bc3 + nh_bc3
        rows[layer_id] = f"| {layer_id} | `MAT_{name.upper()}` | {note} |"
        print(f"Packed [{layer_id:02d}] {name:10s} ({note})")

    order = [layer[0] for layer in LAYERS]
    blob = struct.pack("<4sHHII", b"WTX1", TEX_SIZE, len(LAYERS), 1, 0) + b"".join(layers[i] for i in order)
    OUT_WTX.write_bytes(blob)
    print(f"\nWrote {OUT_WTX} ({len(blob) / (1024 * 1024):.2f} MB, {len(LAYERS)} layers)")

    sources_md = (
        "# HD Texture Pack Sources\n\n"
        "Generated by `tools/textures/fetch_cc0.py` and `tools/textures/pack_textures.py`.\n"
        "All Poly Haven textures are licensed **CC0 1.0 Universal (Public Domain)**.\n\n"
        "| Layer | Material | Source |\n"
        "|---:|---|---|\n"
        + "\n".join(rows[i] for i in order)
        + "\n"
    )
    OUT_SOURCES.write_text(sources_md, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
