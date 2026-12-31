#!/usr/bin/env python3
"""Image-based procedural texture generator and PBR texture library builder for Wiel RTS.

Analyzes reference images (palette, 2D FFT spectral energy, anisotropy, contrast, and
surface gloss) and synthesizes 100% seamless tileable procedural textures + full PBR
maps (albedo, neutral albedo modulation, tangent-space normal, height, cavity AO,
roughness) plus a `library.json` manifest and visual contact sheet.

Synthesis modes:
  - `spectral`: Iterative Heeger-Bergen style 2D FFT magnitude + phase-randomized
    synthesis with toroidal domain warping and color-distribution matching.
  - `organic`:  Pure periodic ridged multifractal + cellular pore + domain-warped
    vein synthesis driven by the reference image's extracted palette, dominant
    frequency, anisotropy, and contrast.
  - `hybrid`:   Combines spectral micro-structure with organic macro-relief.

Usage:
  python tools/textures/image_proc_gen.py --input path/to/images --out assets/textures/library
  python tools/textures/image_proc_gen.py --single image.png --mode spectral --seed 42 --out out_dir
"""

from __future__ import annotations

import argparse
import io
import json
import math
import pathlib
import re
import struct
from dataclasses import dataclass, asdict
from typing import Iterable

import numpy as np
from PIL import Image, ImageDraw

IMAGE_EXTS = {".png", ".jpg", ".jpeg", ".webp", ".bmp"}


@dataclass
class ImageDNA:
    """Compact procedural descriptor extracted from a reference image."""
    palette_rgb: list[list[float]]  # 6 sorted dark->bright RGB colors in [0, 1]
    mean_rgb: list[float]
    std_rgb: list[float]
    dominant_freq: float            # cycles across tile (2..16)
    anisotropy: float               # 0 = isotropic, 1 = strongly directional
    angle_rad: float                # principal ridge orientation
    contrast: float                 # luminance std
    glossiness: float               # 0 = matte, 1 = wet/glossy


def _slugify(name: str) -> str:
    s = re.sub(r"[^a-zA-Z0-9]+", "_", name.lower()).strip("_")
    return s[:40] or "texture"


def load_square_rgb(path: pathlib.Path, size: int, crop_margin: float = 0.0) -> np.ndarray:
    """Load an image as float32 RGB in [0, 1], center-cropped to a square."""
    img = Image.open(path).convert("RGB")
    w, h = img.size
    if crop_margin > 0.0:
        mx = int(w * crop_margin)
        my = int(h * crop_margin)
        if w - 2 * mx >= 32 and h - 2 * my >= 32:
            img = img.crop((mx, my, w - mx, h - my))
            w, h = img.size
    side = min(w, h)
    left = (w - side) // 2
    top = (h - side) // 2
    img = img.crop((left, top, left + side, top + side))
    img = img.resize((size, size), Image.Resampling.LANCZOS)
    return np.asarray(img, dtype=np.float32) / 255.0


def luminance(rgb: np.ndarray) -> np.ndarray:
    return 0.299 * rgb[..., 0] + 0.587 * rgb[..., 1] + 0.114 * rgb[..., 2]


def make_seamless_mirror_blend(rgb: np.ndarray, band: float = 0.14) -> np.ndarray:
    """Softly blend borders using offset toroidal cross-fade so FFT has no edge jump."""
    h, w, _ = rgb.shape
    shifted = np.roll(np.roll(rgb, h // 2, axis=0), w // 2, axis=1)
    y = np.linspace(-1.0, 1.0, h, dtype=np.float32)[:, None]
    x = np.linspace(-1.0, 1.0, w, dtype=np.float32)[None, :]
    # Diamond/box distance to center: 0 at center, 1 at border
    d = np.maximum(np.abs(x), np.abs(y))
    t = np.clip((d - (1.0 - band * 2.0)) / max(band * 2.0, 1e-4), 0.0, 1.0)
    mask = t * t * (3.0 - 2.0 * t)
    return rgb * (1.0 - mask[..., None]) + shifted * mask[..., None]


def extract_dna(rgb: np.ndarray, seed: int = 0) -> ImageDNA:
    """Analyze palette, spatial frequency, anisotropy, and gloss from an RGB image."""
    rng = np.random.default_rng(seed)
    h, w, _ = rgb.shape
    lum = luminance(rgb)
    mean_rgb = [float(np.mean(rgb[..., c])) for c in range(3)]
    std_rgb = [float(np.std(rgb[..., c])) for c in range(3)]
    contrast = float(np.std(lum))

    # Deterministic 6-color k-means on subsampled pixels
    flat = rgb.reshape(-1, 3)
    idx = rng.choice(flat.shape[0], size=min(4096, flat.shape[0]), replace=False)
    sample = flat[idx]
    k = 6
    # Initialize centers at luminance quantiles for stability
    s_lum = 0.299 * sample[:, 0] + 0.587 * sample[:, 1] + 0.114 * sample[:, 2]
    qs = np.quantile(s_lum, np.linspace(0.05, 0.95, k))
    centers = np.zeros((k, 3), dtype=np.float32)
    for i, q in enumerate(qs):
        nearest = int(np.argmin(np.abs(s_lum - q)))
        centers[i] = sample[nearest]
    for _ in range(10):
        dists = np.sum((sample[:, None, :] - centers[None, :, :]) ** 2, axis=-1)
        labels = np.argmin(dists, axis=1)
        for i in range(k):
            pts = sample[labels == i]
            if len(pts) > 0:
                centers[i] = np.mean(pts, axis=0)
    c_lum = 0.299 * centers[:, 0] + 0.587 * centers[:, 1] + 0.114 * centers[:, 2]
    order = np.argsort(c_lum)
    palette_rgb = [[round(float(v), 4) for v in centers[i]] for i in order]

    # 2D FFT spectral analysis (with Hann window to suppress border cross)
    win = np.hanning(h)[:, None] * np.hanning(w)[None, :]
    spec = np.abs(np.fft.fftshift(np.fft.fft2((lum - np.mean(lum)) * win))) ** 2
    cy, cx = h // 2, w // 2
    yy, xx = np.mgrid[0:h, 0:w]
    dy = (yy - cy).astype(np.float32)
    dx = (xx - cx).astype(np.float32)
    rr = np.sqrt(dx * dx + dy * dy)
    band = (rr >= 2.0) & (rr <= min(h, w) * 0.22)
    energy = spec * band
    total = float(np.sum(energy)) + 1e-8
    dominant_freq = float(np.clip(np.sum(rr * energy) / total, 2.5, 16.0))

    # Structure tensor on power spectrum for anisotropy
    m_xx = float(np.sum((dx * dx) * energy) / total)
    m_yy = float(np.sum((dy * dy) * energy) / total)
    m_xy = float(np.sum((dx * dy) * energy) / total)
    trace = m_xx + m_yy + 1e-8
    diff = math.hypot(m_xx - m_yy, 2.0 * m_xy)
    anisotropy = float(np.clip(diff / trace, 0.0, 0.92))
    # Ridge direction is perpendicular to spectral principal axis
    angle_rad = 0.5 * math.atan2(2.0 * m_xy, m_xx - m_yy) + math.pi * 0.5

    # Estimate glossiness from bright highlight tail (p98 - p75)
    p75, p98 = np.quantile(lum, [0.75, 0.98])
    glossiness = float(np.clip((p98 - p75) * 2.6, 0.08, 0.95))

    return ImageDNA(
        palette_rgb=palette_rgb,
        mean_rgb=[round(x, 4) for x in mean_rgb],
        std_rgb=[round(x, 4) for x in std_rgb],
        dominant_freq=round(dominant_freq, 3),
        anisotropy=round(anisotropy, 3),
        angle_rad=round(angle_rad, 4),
        contrast=round(contrast, 4),
        glossiness=round(glossiness, 3),
    )


def _periodic_value_noise(size: int, freq: int, rng: np.random.Generator) -> np.ndarray:
    """Fast 100% tileable 2D smooth value noise via bilinear-cubic interpolation on a torus."""
    freq = max(2, int(freq))
    grid = rng.random((freq, freq), dtype=np.float32)
    u = np.linspace(0.0, freq, size, endpoint=False, dtype=np.float32)
    v = np.linspace(0.0, freq, size, endpoint=False, dtype=np.float32)
    xi = np.floor(u).astype(np.int32)
    yi = np.floor(v).astype(np.int32)
    fx = u - xi
    fy = v - yi
    # Quintic smoothstep
    sx = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0)
    sy = fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0)
    x0 = xi % freq
    x1 = (xi + 1) % freq
    y0 = yi % freq
    y1 = (yi + 1) % freq

    v00 = grid[y0[:, None], x0[None, :]]
    v10 = grid[y0[:, None], x1[None, :]]
    v01 = grid[y1[:, None], x0[None, :]]
    v11 = grid[y1[:, None], x1[None, :]]
    top = v00 + (v10 - v00) * sx[None, :]
    bot = v01 + (v11 - v01) * sx[None, :]
    return top + (bot - top) * sy[:, None]


def _periodic_fbm(size: int, base_freq: int, octaves: int, rng: np.random.Generator, ridged: bool = False) -> np.ndarray:
    acc = np.zeros((size, size), dtype=np.float32)
    amp = 0.5
    norm = 0.0
    freq = max(2, base_freq)
    for _ in range(octaves):
        n = _periodic_value_noise(size, min(freq, size // 2), rng)
        if ridged:
            n = 1.0 - np.abs(n * 2.0 - 1.0)
            n = n * n
        acc += n * amp
        norm += amp
        amp *= 0.52
        freq *= 2
    return acc / max(norm, 1e-6)


def _periodic_voronoi(size: int, cells: int, rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray]:
    """Tileable toroidal Worley/Voronoi F1 and (F2 - F1) ridge distances."""
    cells = max(3, min(cells, 32))
    px = rng.random((cells, cells), dtype=np.float32)
    py = rng.random((cells, cells), dtype=np.float32)
    u = np.linspace(0.0, cells, size, endpoint=False, dtype=np.float32)[None, :]
    v = np.linspace(0.0, cells, size, endpoint=False, dtype=np.float32)[:, None]
    ci = np.floor(u).astype(np.int32)
    cj = np.floor(v).astype(np.int32)
    f1 = np.full((size, size), 1e6, dtype=np.float32)
    f2 = np.full((size, size), 1e6, dtype=np.float32)
    for dj in (-1, 0, 1):
        ny = (cj + dj) % cells
        for di in (-1, 0, 1):
            nx = (ci + di) % cells
            dx = (ci + di + px[ny, nx]) - u
            dy = (cj + dj + py[ny, nx]) - v
            d = np.sqrt(dx * dx + dy * dy)
            closer = d < f1
            f2 = np.where(closer, f1, np.minimum(f2, d))
            f1 = np.where(closer, d, f1)
    return np.clip(f1, 0.0, 1.4), np.clip(f2 - f1, 0.0, 1.4)


def _warp_toroidal(img: np.ndarray, dx: np.ndarray, dy: np.ndarray) -> np.ndarray:
    """Bilinearly sample an image (H,W) or (H,W,C) with periodic wrap-around."""
    h, w = img.shape[:2]
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    sx = (xx + dx) % w
    sy = (yy + dy) % h
    x0 = np.floor(sx).astype(np.int32) % w
    y0 = np.floor(sy).astype(np.int32) % h
    x1 = (x0 + 1) % w
    y1 = (y0 + 1) % h
    fx = sx - np.floor(sx)
    fy = sy - np.floor(sy)
    if img.ndim == 3:
        fx = fx[..., None]
        fy = fy[..., None]
    c00 = img[y0, x0]
    c10 = img[y0, x1]
    c01 = img[y1, x0]
    c11 = img[y1, x1]
    top = c00 + (c10 - c00) * fx
    bot = c01 + (c11 - c01) * fx
    return top + (bot - top) * fy


def _match_histogram_1d(src: np.ndarray, ref: np.ndarray) -> np.ndarray:
    """Exact quantile histogram transfer from ref to src."""
    src_flat = src.ravel()
    ref_flat = ref.ravel()
    order = np.argsort(src_flat)
    ref_sorted = np.sort(ref_flat)
    if len(ref_sorted) != len(src_flat):
        idx = np.linspace(0, len(ref_sorted) - 1, len(src_flat)).astype(np.int32)
        ref_sorted = ref_sorted[idx]
    out = np.empty_like(src_flat)
    out[order] = ref_sorted
    return out.reshape(src.shape)


def _match_rgb_pca(src: np.ndarray, ref: np.ndarray) -> np.ndarray:
    """Match RGB distribution along principal color axes (preserves hue relationships)."""
    s = src.reshape(-1, 3)
    r = ref.reshape(-1, 3)
    r_mean = np.mean(r, axis=0)
    cov = np.cov((r - r_mean).T)
    eigvals, eigvecs = np.linalg.eigh(cov)
    # Project both into reference PCA basis, match each axis histogram, project back
    s_proj = (s - np.mean(s, axis=0)) @ eigvecs
    r_proj = (r - r_mean) @ eigvecs
    matched = np.empty_like(s_proj)
    for c in range(3):
        matched[:, c] = _match_histogram_1d(s_proj[:, c], r_proj[:, c])
    out = matched @ eigvecs.T + r_mean
    return np.clip(out.reshape(src.shape), 0.0, 1.0)


def synthesize_spectral(ref_rgb: np.ndarray, size: int, seed: int, warp_strength: float = 0.06) -> np.ndarray:
    """Heeger-Bergen inspired iterative FFT phase-randomized procedural synthesis.

    Produces a brand-new 100% seamless tileable texture that matches the reference's
    multi-scale power spectrum and exact RGB color distribution, with organic domain warp.
    """
    rng = np.random.default_rng(seed)
    ref = make_seamless_mirror_blend(ref_rgb, band=0.12)
    if ref.shape[0] != size:
        pil = Image.fromarray((np.clip(ref, 0, 1) * 255).astype(np.uint8))
        ref = np.asarray(pil.resize((size, size), Image.Resampling.LANCZOS), dtype=np.float32) / 255.0

    # Target FFT magnitudes per channel
    ref_mag = [np.abs(np.fft.fft2(ref[..., c])) for c in range(3)]

    # Start from a single shared random phase field across RGB (preserves channel coherence!)
    noise = rng.standard_normal((size, size)).astype(np.float32)
    shared_phase = np.angle(np.fft.fft2(noise))
    out = np.zeros((size, size, 3), dtype=np.float32)
    for c in range(3):
        out[..., c] = np.real(np.fft.ifft2(ref_mag[c] * np.exp(1j * shared_phase))).astype(np.float32)

    # 3 iterative spectrum + PCA-color histogram matching passes
    for _ in range(3):
        out = _match_rgb_pca(out, ref)
        # Re-impose exact target magnitude while keeping coherent updated phases
        lum_phase = np.angle(np.fft.fft2(luminance(out)))
        for c in range(3):
            c_phase = np.angle(np.fft.fft2(out[..., c]))
            # Blend channel phase gently toward luminance phase to avoid chromatic fringing
            blended_phase = np.angle(0.75 * np.exp(1j * c_phase) + 0.25 * np.exp(1j * lum_phase))
            out[..., c] = np.real(np.fft.ifft2(ref_mag[c] * np.exp(1j * blended_phase))).astype(np.float32)

    out = _match_rgb_pca(out, ref)

    # Subtle periodic domain warp for fresh organic flow while preserving exact seamlessness
    if warp_strength > 0.0:
        wx = (_periodic_fbm(size, 3, 3, rng) - 0.5) * (size * warp_strength)
        wy = (_periodic_fbm(size, 3, 3, rng) - 0.5) * (size * warp_strength)
        out = _warp_toroidal(out, wx, wy)

    return np.clip(out, 0.0, 1.0)


def synthesize_organic(dna: ImageDNA, size: int, seed: int) -> np.ndarray:
    """Pure procedural synthesis driven entirely by the extracted ImageDNA.

    Generates double domain-warped periodic ridged multifractal veins, multi-scale
    Voronoi cellular pores, and crisp micro-relief, then grades through the
    reference's extracted 6-color palette.
    """
    rng = np.random.default_rng(seed)
    base_freq = max(3, min(10, int(round(dna.dominant_freq * 0.72))))

    # Two-stage periodic domain warp for organic flowing veins & folds
    wx0 = (_periodic_fbm(size, max(2, base_freq // 2), 3, rng) - 0.5) * (size * 0.12)
    wy0 = (_periodic_fbm(size, max(2, base_freq // 2), 3, rng) - 0.5) * (size * 0.12)
    wx = _warp_toroidal(_periodic_fbm(size, base_freq, 4, rng) - 0.5, wx0, wy0) * (size * 0.10)
    wy = _warp_toroidal(_periodic_fbm(size, base_freq, 4, rng) - 0.5, wx0, wy0) * (size * 0.10)

    # Anisotropic directional ribs if reference has directional flow
    if dna.anisotropy > 0.18:
        yy, xx = np.mgrid[0:size, 0:size].astype(np.float32) / size
        k_int = max(3, int(round(dna.dominant_freq * 1.1)))
        kx = int(round(math.cos(dna.angle_rad) * k_int))
        ky = int(round(math.sin(dna.angle_rad) * k_int))
        if kx == 0 and ky == 0:
            kx = k_int
        phase = (xx * kx + yy * ky) * math.tau
        ribs = np.abs(np.sin(phase + (_periodic_fbm(size, 4, 4, rng) - 0.5) * 5.2))
        ribs = _warp_toroidal(ribs, wx * 0.75, wy * 0.75)
    else:
        ribs = _warp_toroidal(_periodic_fbm(size, base_freq * 2, 4, rng, ridged=True), wx * 0.5, wy * 0.5)

    # Multi-scale ridged veins + fine cellular pores
    ridged_macro = _warp_toroidal(_periodic_fbm(size, base_freq, 5, rng, ridged=True), wx, wy)
    ridged_fine = _warp_toroidal(_periodic_fbm(size, min(28, base_freq * 3), 4, rng, ridged=True), wx * 0.4, wy * 0.4)
    f1, edge = _periodic_voronoi(size, max(5, base_freq + 3), rng)
    f1_w = _warp_toroidal(f1, wx * 0.7, wy * 0.7)
    edge_w = _warp_toroidal(edge, wx * 0.7, wy * 0.7)
    micro = _periodic_fbm(size, min(48, base_freq * 5), 3, rng, ridged=False)

    # Combine with crisp ridge crests and deep cavities
    veins = np.clip(1.0 - edge_w * 2.4, 0.0, 1.0) ** 1.6
    pores = np.clip(1.0 - f1_w * 1.25, 0.0, 1.0)
    height = (
        0.34 * ridged_macro
        + 0.22 * ridged_fine
        + 0.16 * veins
        + 0.14 * ribs
        + 0.08 * pores
        + 0.06 * micro
    )
    h_lo, h_hi = np.quantile(height, [0.02, 0.98])
    t = np.clip((height - h_lo) / max(h_hi - h_lo, 1e-4), 0.0, 1.0)

    # Interpolate through the 6-stop extracted palette
    pal = np.array(dna.palette_rgb, dtype=np.float32)
    pos = t * (len(pal) - 1)
    i0 = np.clip(np.floor(pos).astype(np.int32), 0, len(pal) - 2)
    frac = (pos - i0)[..., None]
    rgb = pal[i0] * (1.0 - frac) + pal[i0 + 1] * frac

    # Crisp micro-cavity shading + wet specular highlights
    gx = np.roll(t, -1, axis=1) - np.roll(t, 1, axis=1)
    gy = np.roll(t, -1, axis=0) - np.roll(t, 1, axis=0)
    if dna.glossiness > 0.30:
        spec = np.clip((-gx * 0.7 - gy * 0.7) * 2.8, 0.0, 1.0) ** 2.6
        rgb = np.clip(rgb + spec[..., None] * (dna.glossiness * 0.32), 0.0, 1.0)

    return np.clip(rgb, 0.0, 1.0)


def make_neutral_albedo(rgb: np.ndarray, contrast: float = 0.55) -> np.ndarray:
    """0.5-centered neutral modulation matching wiel-engine shaders."""
    lum = luminance(rgb)
    mean = float(np.mean(lum))
    std = max(float(np.std(lum)), 1e-4)
    chroma = rgb - lum[..., None]
    norm_lum = 0.5 + ((lum - mean) / (std * 2.5)) * (0.42 * contrast)
    out = norm_lum[..., None] + chroma * (0.14 * contrast)
    return np.clip(out, 0.12, 0.88)


def derive_pbr_maps(
    rgb: np.ndarray,
    normal_strength: float = 6.8,
    rough_range: tuple[float, float] = (0.14, 0.88),
) -> dict[str, np.ndarray]:
    """Derive high-relief seamless height, tangent-space normal, cavity AO, roughness, and neutral albedo."""
    lum = luminance(rgb)
    # Multi-scale height: keep macro relief (0.55) + crisp high-passed meso/micro relief (0.45)
    fft_l = np.fft.fft2(lum)
    h, w = lum.shape
    fy = np.fft.fftfreq(h)[:, None]
    fx = np.fft.fftfreq(w)[None, :]
    r = np.sqrt(fx * fx + fy * fy)
    hp = 1.0 - np.exp(-((r * h) / 1.4) ** 2)
    detail_h = np.real(np.fft.ifft2(fft_l * hp)).astype(np.float32)
    d_lo, d_hi = np.quantile(detail_h, [0.02, 0.98])
    detail_h = np.clip((detail_h - d_lo) / max(d_hi - d_lo, 1e-4), 0.0, 1.0)
    m_lo, m_hi = np.quantile(lum, [0.02, 0.98])
    macro_h = np.clip((lum - m_lo) / max(m_hi - m_lo, 1e-4), 0.0, 1.0)
    raw_h = 0.52 * macro_h + 0.48 * detail_h
    # S-curve contrast shaping so pits sink deep and ridges stand tall for Steep POM
    height = raw_h * raw_h * (3.0 - 2.0 * raw_h)
    lo, hi = np.quantile(height, [0.01, 0.99])
    height = np.clip((height - lo) / max(hi - lo, 1e-4), 0.0, 1.0)

    # Tileable 3x3 Sobel normal (strong sculpted relief matching MAT_RESIN)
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
    scale = max(1.0, h / 512.0)
    nx = -dhdx * normal_strength * scale
    ny = -dhdy * normal_strength * scale
    inv_len = 1.0 / np.sqrt(nx * nx + ny * ny + 1.0)
    normal = np.stack([
        (nx * inv_len) * 0.5 + 0.5,
        (ny * inv_len) * 0.5 + 0.5,
        inv_len * 0.5 + 0.5,
    ], axis=-1)

    # Deep multi-radius cavity AO (darkens crevices & pores sharply)
    blur_s = (height + xm + xp + ym + yp) * 0.2
    blur_l = (
        np.roll(height, 5, axis=1) + np.roll(height, -5, axis=1)
        + np.roll(height, 5, axis=0) + np.roll(height, -5, axis=0)
    ) * 0.25
    cavity = np.clip(0.45 + height * 0.35 + (height - blur_s) * 2.8 + (height - blur_l) * 1.9, 0.05, 1.0)

    # Roughness: glossy wet crests, rough dark crevices
    r_lo, r_hi = rough_range
    rough = np.clip(r_hi - (height ** 1.35) * (r_hi - r_lo) * 0.92 + (1.0 - cavity) * 0.12, 0.08, 0.98)

    # Pack glTF ORM (R=AO, G=Roughness, B=Metallic=0)
    orm = np.stack([cavity, rough, np.zeros_like(rough)], axis=-1)

    return {
        "albedo": np.clip(rgb, 0.0, 1.0),
        "albedo_neutral": make_neutral_albedo(rgb),
        "normal": np.clip(normal, 0.0, 1.0),
        "height": height,
        "ao": cavity,
        "roughness": rough,
        "orm": np.clip(orm, 0.0, 1.0),
    }


def _png_bytes(arr: np.ndarray, size: int | None = None) -> bytes:
    u8 = np.clip(np.round(arr * 255.0), 0, 255).astype(np.uint8)
    im = Image.fromarray(u8)
    if size is not None and im.size != (size, size):
        im = im.resize((size, size), Image.Resampling.LANCZOS)
    buf = io.BytesIO()
    im.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def _build_swatch_geometry() -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """Build a UV-mapped 3D texture showcase monolith (2.2m tiled slab + 0.52m sphere)."""
    pos_list: list[list[float]] = []
    nrm_list: list[list[float]] = []
    uv_list: list[list[float]] = []
    idx_list: list[int] = []

    def add_quad(p0, p1, p2, p3, n, uv_scale=(2.0, 2.0)):
        base = len(pos_list)
        pos_list.extend([p0, p1, p2, p3])
        nrm_list.extend([n, n, n, n])
        u, v = uv_scale
        uv_list.extend([[0.0, v], [u, v], [u, 0.0], [0.0, 0.0]])
        idx_list.extend([base, base + 1, base + 2, base, base + 2, base + 3])

    # Upright tiled display wall: X in [-1.1, 1.1], Y in [0.15, 2.35], Z in [-0.12, 0.12]
    hw, y0, y1, hd = 1.1, 0.15, 2.35, 0.10
    add_quad([-hw, y0, hd], [hw, y0, hd], [hw, y1, hd], [-hw, y1, hd], [0.0, 0.0, 1.0], (2.0, 2.0))
    add_quad([hw, y0, -hd], [-hw, y0, -hd], [-hw, y1, -hd], [hw, y1, -hd], [0.0, 0.0, -1.0], (2.0, 2.0))
    add_quad([-hw, y0, -hd], [-hw, y0, hd], [-hw, y1, hd], [-hw, y1, -hd], [-1.0, 0.0, 0.0], (0.2, 2.0))
    add_quad([hw, y0, hd], [hw, y0, -hd], [hw, y1, -hd], [hw, y1, hd], [1.0, 0.0, 0.0], (0.2, 2.0))
    add_quad([-hw, y1, hd], [hw, y1, hd], [hw, y1, -hd], [-hw, y1, -hd], [0.0, 1.0, 0.0], (2.0, 0.2))

    # Flat ground inspection pad in front of the wall: X in [-1.1, 1.1], Y = 0.04, Z in [0.25, 2.05]
    add_quad([-hw, 0.04, 2.05], [hw, 0.04, 2.05], [hw, 0.04, 0.25], [-hw, 0.04, 0.25], [0.0, 1.0, 0.0], (2.0, 2.0))

    # UV-mapped material sphere at (0.0, 0.62, 0.88), radius 0.46
    cx, cy, cz, rad = 0.0, 0.62, 0.88, 0.46
    rings, segs = 16, 24
    s_base = len(pos_list)
    for r in range(rings + 1):
        phi = math.pi * r / rings
        sp, cp = math.sin(phi), math.cos(phi)
        for s in range(segs + 1):
            theta = math.tau * s / segs
            nx = sp * math.cos(theta)
            ny = cp
            nz = sp * math.sin(theta)
            pos_list.append([cx + nx * rad, cy + ny * rad, cz + nz * rad])
            nrm_list.append([nx, ny, nz])
            uv_list.append([s / segs * 2.0, r / rings * 1.5])
    stride = segs + 1
    for r in range(rings):
        for s in range(segs):
            i0 = s_base + r * stride + s
            i1 = i0 + 1
            i2 = i0 + stride
            i3 = i2 + 1
            idx_list.extend([i0, i1, i2, i1, i3, i2])

    return (
        np.array(pos_list, dtype=np.float32),
        np.array(nrm_list, dtype=np.float32),
        np.array(uv_list, dtype=np.float32),
        np.array(idx_list, dtype=np.uint32),
    )


def write_swatch_glb(maps: dict[str, np.ndarray], out_path: pathlib.Path, glb_tex_size: int = 512) -> None:
    """Export a self-contained glTF 2.0 .glb swatch pedestal with embedded PBR PNG textures.

    Packs the normalized height map into the alpha channel of `normalTexture` (RGBA) so
    wiel-engine's `pbr_asset.wgsl` automatically enables Steep POM + soft self-shadowing.
    """
    pos, nrm, uv, idx = _build_swatch_geometry()
    albedo_png = _png_bytes(maps["albedo"], glb_tex_size)
    # Pack RGB tangent-space normal + A height for Steep POM + self-shadowing
    nrm_rgba = np.concatenate([maps["normal"][..., :3], maps["height"][..., None]], axis=-1)
    normal_png = _png_bytes(nrm_rgba, glb_tex_size)
    orm_png = _png_bytes(maps["orm"], glb_tex_size)

    chunks_data = [
        pos.tobytes(),
        nrm.tobytes(),
        uv.tobytes(),
        idx.tobytes(),
        albedo_png,
        normal_png,
        orm_png,
    ]
    bin_blob = bytearray()
    views = []
    for raw in chunks_data:
        while len(bin_blob) % 4 != 0:
            bin_blob.append(0)
        offset = len(bin_blob)
        bin_blob.extend(raw)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(raw)})
    while len(bin_blob) % 4 != 0:
        bin_blob.append(0)

    pmin = [float(x) for x in pos.min(axis=0)]
    pmax = [float(x) for x in pos.max(axis=0)]
    gltf = {
        "asset": {"version": "2.0", "generator": "wiel-rts image_proc_gen.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": len(pos), "type": "VEC3", "min": pmin, "max": pmax},
            {"bufferView": 1, "componentType": 5126, "count": len(nrm), "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": len(uv), "type": "VEC2"},
            {"bufferView": 3, "componentType": 5125, "count": len(idx), "type": "SCALAR"},
        ],
        "images": [
            {"bufferView": 4, "mimeType": "image/png"},
            {"bufferView": 5, "mimeType": "image/png"},
            {"bufferView": 6, "mimeType": "image/png"},
        ],
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}],
        "textures": [
            {"sampler": 0, "source": 0},
            {"sampler": 0, "source": 1},
            {"sampler": 0, "source": 2},
        ],
        "materials": [{
            "name": "LibrarySwatch",
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "metallicFactor": 0.0,
                "roughnessFactor": 1.0,
                "baseColorTexture": {"index": 0},
                "metallicRoughnessTexture": {"index": 2},
            },
            "normalTexture": {"index": 1, "scale": 1.0},
            "occlusionTexture": {"index": 2, "strength": 0.85},
        }],
        "meshes": [{
            "primitives": [{
                "attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2},
                "indices": 3,
                "material": 0,
            }]
        }],
    }
    json_bytes = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    while len(json_bytes) % 4 != 0:
        json_bytes += b" "

    total_len = 12 + 8 + len(json_bytes) + 8 + len(bin_blob)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with out_path.open("wb") as f:
        f.write(struct.pack("<III", 0x46546C67, 2, total_len))
        f.write(struct.pack("<II", len(json_bytes), 0x4E4F534A))
        f.write(json_bytes)
        f.write(struct.pack("<II", len(bin_blob), 0x004E4942))
        f.write(bin_blob)


def save_image(arr: np.ndarray, path: pathlib.Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    u8 = np.clip(np.round(arr * 255.0), 0, 255).astype(np.uint8)
    Image.fromarray(u8).save(path)


def build_contact_sheet(entries: list[dict], base_dir: pathlib.Path, out_path: pathlib.Path, thumb: int = 256) -> None:
    """Create a labeled grid preview of all library textures."""
    if not entries:
        return
    cols = 4
    rows = math.ceil(len(entries) / cols)
    pad = 12
    label_h = 26
    sheet_w = cols * (thumb + pad) + pad
    sheet_h = rows * (thumb + label_h + pad) + pad
    canvas = Image.new("RGB", (sheet_w, sheet_h), (18, 20, 24))
    draw = ImageDraw.Draw(canvas)
    for idx, entry in enumerate(entries):
        col = idx % cols
        row = idx // cols
        x = pad + col * (thumb + pad)
        y = pad + row * (thumb + label_h + pad)
        albedo_path = base_dir / entry["albedo"]
        if albedo_path.exists():
            im = Image.open(albedo_path).convert("RGB").resize((thumb, thumb), Image.Resampling.LANCZOS)
            canvas.paste(im, (x, y))
        tag = f"{entry['name']} [{entry['kind']}]"
        draw.text((x + 4, y + thumb + 5), tag[:34], fill=(225, 228, 234))
    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path)


def process_folder(
    input_dir: pathlib.Path,
    out_dir: pathlib.Path,
    size: int = 512,
    seed: int = 1337,
    modes: Iterable[str] = ("spectral", "organic"),
    include_source_as: str | None = None,
) -> list[dict]:
    """Generate procedural textures + PBR maps for every image in `input_dir`."""
    files = sorted(p for p in input_dir.iterdir() if p.is_file() and p.suffix.lower() in IMAGE_EXTS)
    entries: list[dict] = []
    for i, path in enumerate(files):
        stem = _slugify(path.stem)
        rgb = load_square_rgb(path, size)
        dna = extract_dna(rgb, seed=seed + i * 17)
        rough_hi = float(np.clip(0.92 - dna.glossiness * 0.42, 0.35, 0.94))
        rough_lo = float(np.clip(rough_hi - 0.32, 0.12, rough_hi - 0.08))

        if include_source_as:
            # Also export the seamless PBR map set for the input image itself (e.g. Banana Pro)
            seamless_src = make_seamless_mirror_blend(rgb, band=0.08)
            maps = derive_pbr_maps(seamless_src, normal_strength=3.6, rough_range=(rough_lo, rough_hi))
            sub = out_dir / "pbr" / f"{stem}_{include_source_as}"
            for k, arr in maps.items():
                save_image(arr, sub / f"{k}.png")
            glb_path = out_dir / "glb" / f"{stem}_{include_source_as}.glb"
            write_swatch_glb(maps, glb_path)
            entries.append({
                "id": f"{stem}_{include_source_as}",
                "name": path.stem.replace("_", " ").upper(),
                "source_file": path.name,
                "kind": include_source_as,
                "tones": [dna.palette_rgb[1], dna.palette_rgb[4]],
                "albedo": str((sub / "albedo.png").relative_to(out_dir)).replace("\\", "/"),
                "albedo_neutral": str((sub / "albedo_neutral.png").relative_to(out_dir)).replace("\\", "/"),
                "normal": str((sub / "normal.png").relative_to(out_dir)).replace("\\", "/"),
                "height": str((sub / "height.png").relative_to(out_dir)).replace("\\", "/"),
                "roughness": str((sub / "roughness.png").relative_to(out_dir)).replace("\\", "/"),
                "ao": str((sub / "ao.png").relative_to(out_dir)).replace("\\", "/"),
                "glb": str(glb_path.relative_to(out_dir)).replace("\\", "/"),
                "dna": asdict(dna),
            })

        for m_idx, mode in enumerate(modes):
            m_seed = seed + i * 97 + m_idx * 1009
            if mode == "spectral":
                gen = synthesize_spectral(rgb, size=size, seed=m_seed)
            elif mode == "organic":
                gen = synthesize_organic(dna, size=size, seed=m_seed)
            elif mode == "hybrid":
                s_img = synthesize_spectral(rgb, size=size, seed=m_seed)
                o_img = synthesize_organic(dna, size=size, seed=m_seed + 7)
                gen = np.clip(s_img * 0.62 + o_img * 0.38, 0.0, 1.0)
            else:
                raise ValueError(f"Unknown synthesis mode: {mode}")

            maps = derive_pbr_maps(gen, normal_strength=3.4, rough_range=(rough_lo, rough_hi))
            sub = out_dir / "procedural" / f"{stem}_{mode}"
            for k, arr in maps.items():
                save_image(arr, sub / f"{k}.png")
            glb_path = out_dir / "glb" / f"{stem}_{mode}.glb"
            write_swatch_glb(maps, glb_path)
            entries.append({
                "id": f"{stem}_{mode}",
                "name": f"{path.stem.replace('_', ' ').upper()} ({mode.upper()})",
                "source_file": path.name,
                "kind": f"proc_{mode}",
                "tones": [dna.palette_rgb[1], dna.palette_rgb[4]],
                "albedo": str((sub / "albedo.png").relative_to(out_dir)).replace("\\", "/"),
                "albedo_neutral": str((sub / "albedo_neutral.png").relative_to(out_dir)).replace("\\", "/"),
                "normal": str((sub / "normal.png").relative_to(out_dir)).replace("\\", "/"),
                "height": str((sub / "height.png").relative_to(out_dir)).replace("\\", "/"),
                "roughness": str((sub / "roughness.png").relative_to(out_dir)).replace("\\", "/"),
                "ao": str((sub / "ao.png").relative_to(out_dir)).replace("\\", "/"),
                "glb": str(glb_path.relative_to(out_dir)).replace("\\", "/"),
                "dna": asdict(dna),
            })

    manifest = {
        "version": 1,
        "tex_size": size,
        "count": len(entries),
        "entries": entries,
    }
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "library.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    build_contact_sheet(entries, out_dir, out_dir / "contact_sheet.png")
    return entries


def main() -> None:
    parser = argparse.ArgumentParser(description="Image-based procedural texture generator for Wiel RTS")
    parser.add_argument("--input", type=pathlib.Path, required=True, help="Folder of reference images (or a single image)")
    parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("assets/textures/library"), help="Output library folder")
    parser.add_argument("--size", type=int, default=512, help="Output texture resolution (default: 512)")
    parser.add_argument("--seed", type=int, default=1337, help="Deterministic RNG seed")
    parser.add_argument("--modes", nargs="+", default=["spectral", "organic"], choices=["spectral", "organic", "hybrid"])
    parser.add_argument("--include-source-as", type=str, default=None, help="Also pack source images as PBR entries under this tag (e.g. banana_pro)")
    args = parser.parse_args()

    if args.input.is_file():
        tmp_entries = []
        rgb = load_square_rgb(args.input, args.size)
        dna = extract_dna(rgb, seed=args.seed)
        for idx, mode in enumerate(args.modes):
            gen = synthesize_spectral(rgb, args.size, args.seed + idx) if mode == "spectral" else synthesize_organic(dna, args.size, args.seed + idx)
            maps = derive_pbr_maps(gen)
            sub = args.out / f"{_slugify(args.input.stem)}_{mode}"
            for k, arr in maps.items():
                save_image(arr, sub / f"{k}.png")
            tmp_entries.append({"name": f"{args.input.stem} ({mode})", "kind": mode, "albedo": str((sub / "albedo.png").relative_to(args.out))})
        print(f"Generated {len(tmp_entries)} procedural texture set(s) in {args.out}")
        return

    entries = process_folder(
        input_dir=args.input,
        out_dir=args.out,
        size=args.size,
        seed=args.seed,
        modes=args.modes,
        include_source_as=args.include_source_as,
    )
    print(f"Generated {len(entries)} library entries in {args.out} (manifest: {args.out / 'library.json'})")


if __name__ == "__main__":
    main()
