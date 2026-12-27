#!/usr/bin/env python3
"""Optional lazy JSON-RPC 2.0 Python/CUDA sidecar for Wiel 3D Studio.

Isolates heavy neural pipelines (commercial-safe MIT / Apache-2.0 defaults:
MV-Adapter, TRELLIS.2-4B, TripoSG, GeoSAM2, HoloPart, Marigold-IID) from the
zero-VRAM Rust core binary. When PyTorch or CUDA is unavailable, returns a
clean structured capability report without crashing.
"""

import importlib.util
import json
import sys


COMMERCIAL_MODELS = {
    "gen.multiview": {"model": "MV-Adapter", "license": "Apache-2.0", "min_vram_gb": 8},
    "gen.image_to_3d": {"model": "TRELLIS.2-4B / TripoSG", "license": "MIT", "min_vram_gb": 8},
    "part.segment": {"model": "Grounded-SAM-2 + GeoSAM2", "license": "Apache-2.0", "min_vram_gb": 8},
    "part.complete_amodal": {"model": "HoloPart", "license": "MIT", "min_vram_gb": 10},
    "tex.delight": {"model": "Marigold-IID-Appearance", "license": "Apache-2.0", "min_vram_gb": 8},
}


def has_pkg(name: str) -> bool:
    return importlib.util.find_spec(name) is not None


def probe_capabilities() -> dict:
    torch_ok = has_pkg("torch")
    cuda_ok = False
    gpu_name = None
    vram_gb = 0.0
    if torch_ok:
        try:
            import torch  # type: ignore

            cuda_ok = bool(torch.cuda.is_available())
            if cuda_ok:
                gpu_name = torch.cuda.get_device_name(0)
                vram_gb = round(torch.cuda.get_device_properties(0).total_memory / (1024**3), 2)
        except Exception:
            cuda_ok = False

    return {
        "worker": "studio_ai_worker",
        "python": sys.version.split()[0],
        "packages": {
            "torch": torch_ok,
            "diffusers": has_pkg("diffusers"),
            "transformers": has_pkg("transformers"),
            "trimesh": has_pkg("trimesh"),
        },
        "cuda_available": cuda_ok,
        "gpu_name": gpu_name,
        "vram_gb": vram_gb,
        "ready_for_neural": bool(torch_ok and cuda_ok and vram_gb >= 8.0),
        "models": COMMERCIAL_MODELS,
    }


def dispatch(method: str, params: dict) -> dict:
    if method == "capabilities":
        return probe_capabilities()
    if method in COMMERCIAL_MODELS:
        caps = probe_capabilities()
        spec = COMMERCIAL_MODELS[method]
        if not caps["ready_for_neural"]:
            return {
                "ok": False,
                "fallback": "rust_parametric",
                "reason": f"{spec['model']} ({spec['license']}) requires PyTorch + CUDA >= {spec['min_vram_gb']} GB VRAM",
                "capabilities": caps,
            }
        return {
            "ok": False,
            "fallback": "rust_parametric",
            "reason": f"{spec['model']} weights not downloaded locally yet; set WIEL_MODEL_CACHE to enable",
            "requested_params": params,
        }
    raise KeyError(f"unknown sidecar method '{method}'")


def main() -> None:
    for raw in sys.stdin:
        line = raw.strip()
        if not line:
            continue
        req_id = None
        try:
            req = json.loads(line)
            req_id = req.get("id")
            result = dispatch(req.get("method", ""), req.get("params") or {})
            resp = {"jsonrpc": "2.0", "id": req_id, "result": result}
        except Exception as exc:
            resp = {"jsonrpc": "2.0", "id": req_id, "error": {"code": -32603, "message": str(exc)}}
        sys.stdout.write(json.dumps(resp) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
