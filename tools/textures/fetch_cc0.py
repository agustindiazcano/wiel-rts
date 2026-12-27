#!/usr/bin/env python3
"""Download curated CC0 PBR material maps from Poly Haven for Wiel RTS."""

from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
import json
import pathlib
import sys
import urllib.request

from scans import SCANS

ROOT = pathlib.Path(__file__).resolve().parent
OUT_DIR = ROOT / "raw" / "polyhaven"
USER_AGENT = "WielRTS-TextureTool/1.0 (https://github.com/agustindiazcano/wiel-rts)"

# (layer_id, material_name, polyhaven_asset_id)
CC0_MATERIALS: list[tuple[int, str, str]] = [
    (0, "terrain", "dirt_floor"),
    (1, "stone", "brick_wall_001"),
    (2, "wood", "wood_floor"),
    (3, "cloth", "hessian_230"),
    (4, "plain", "white_plaster_02"),
    (5, "paint", "metal_plate_02"),
    (6, "concrete", "brushed_concrete"),
    (7, "foliage", "leafy_grass"),
    (8, "resin", "coral_mud_01"),
    (9, "skin", "leather_white"),
    (10, "gunmetal", "metal_plate"),
    (11, "bark", "bark_brown_01"),
    (12, "rock", "cliff_side"),
    (13, "camo", "waffle_pique_cotton"),
    (14, "chitin", "brown_leather"),
    (15, "twill", "denim_fabric"),
    (16, "molded", "rubberized_track"),
    (17, "anodized", "blue_metal_plate"),
]

# Maps we look for in Poly Haven's /files/{id} response, in priority order.
WANTED_MAPS = {
    "diffuse": ("Diffuse", "diff", "col"),
    "rough": ("Rough", "rough", "arm"),
    "nor_gl": ("nor_gl", "nor_dx"),
    "disp": ("Displacement", "disp", "bump"),
    "ao": ("AO", "ao"),
}


def fetch_json(url: str) -> dict:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read())


def download_file(url: str, dest: pathlib.Path) -> None:
    if dest.exists() and dest.stat().st_size > 0:
        return
    dest.parent.mkdir(parents=True, exist_ok=True)
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=60) as resp:
        dest.write_bytes(resp.read())


def pick_url(files_json: dict, aliases: tuple[str, ...], sizes: tuple[str, ...]) -> tuple[str, str] | None:
    for key in aliases:
        if key not in files_json:
            continue
        node = files_json[key]
        for res in sizes:
            if res not in node:
                continue
            for fmt in ("jpg", "png"):
                if fmt in node[res] and "url" in node[res][fmt]:
                    return node[res][fmt]["url"], fmt
    return None


def fetch_one(entry: tuple[int, str, str]) -> str:
    layer_id, name, asset_id = entry
    mat_dir = OUT_DIR / f"{layer_id:02d}_{name}"
    if mat_dir.exists() and len(list(mat_dir.glob("*.*"))) >= 4:
        return f"[{layer_id:02d}] {name:10s} <- cached ({asset_id})"
    files = fetch_json(f"https://api.polyhaven.com/files/{asset_id}")
    mat_dir.mkdir(parents=True, exist_ok=True)
    found = []
    sizes = (SCANS[layer_id].resolution,) if layer_id in SCANS else ("1k", "2k")
    for map_role, aliases in WANTED_MAPS.items():
        picked = pick_url(files, aliases, sizes)
        if not picked:
            continue
        url, ext = picked
        dest = mat_dir / f"{map_role}.{ext}"
        download_file(url, dest)
        found.append(f"{map_role}.{ext}")
    return f"[{layer_id:02d}] {name:10s} <- polyhaven:{asset_id} ({', '.join(found)})"


def main() -> int:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(max_workers=6) as pool:
        for line in pool.map(fetch_one, CC0_MATERIALS):
            print(line, flush=True)
    print("All Poly Haven CC0 maps fetched.", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
