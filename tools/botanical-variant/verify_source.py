"""Verify the exact CC0 source files locally; does not perform network requests."""
import hashlib,json,sys
from pathlib import Path
manifest=json.loads(Path(__file__).with_name("sources.json").read_text())
for name,meta in manifest.items():
    b=(Path(sys.argv[1])/name).read_bytes()
    if len(b)!=meta["size"] or hashlib.md5(b).hexdigest()!=meta["md5"]:
        raise ValueError(f"Source does not match pinned manifest: {name}")
print(f"Verified {len(manifest)} source files")
