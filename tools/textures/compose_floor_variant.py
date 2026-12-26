#!/usr/bin/env python3
"""Compose a separate opt-in HD pack, changing only the licensed wood layer."""
import argparse
from pathlib import Path
import struct
import hashlib

HEADER = struct.Struct("<4sHHII")
ENTRY_LEN = 4 + 2 * 512 * 512
WOOD_ID = 2
CANDIDATE_SHAS = {
    "2e966e8ab8708401787f0bfc0780746010ba867e2ca7aa1356d3a7bd614a2bce",
    "b44377674e6ae77c6c05365cc028854b298b6fc26d0328d680e3067cfd6ed3b7",
}

def split(data):
    if len(data) < HEADER.size:
        raise ValueError("Truncated WTX1 header")
    magic, dim, count, flags, reserved = HEADER.unpack_from(data)
    if (magic, dim, flags, reserved) != (b"WTX1", 512, 1, 0):
        raise ValueError("Expected 512x512 BC3 WTX1")
    if count == 0 or len(data) != HEADER.size + ENTRY_LEN * count:
        raise ValueError("Invalid layer count or length")
    entries = [data[i:i+ENTRY_LEN] for i in range(HEADER.size, len(data), ENTRY_LEN)]
    ids = [e[0] for e in entries]
    if len(set(ids)) != count or any(e[1:4] != b"\0\0\0" for e in entries):
        raise ValueError("Duplicate ID or invalid padding")
    return entries

def compose(base, candidate):
    entries = split(base)
    new = split(candidate)
    if (len(new) != 1 or new[0][0] != WOOD_ID or
            hashlib.sha256(candidate).hexdigest() not in CANDIDATE_SHAS):
        raise ValueError("Not the verified floor variant")
    if not any(e[0] == WOOD_ID for e in entries):
        raise ValueError("Base has no wood layer")
    return base[:HEADER.size] + b"".join(new[0] if e[0] == WOOD_ID else e for e in entries)

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("candidate", type=Path)
    p.add_argument("output", type=Path, help="New path; existing files are never overwritten")
    a = p.parse_args()
    result = compose(a.base.read_bytes(), a.candidate.read_bytes())
    with a.output.open("xb") as f:
        f.write(result)
