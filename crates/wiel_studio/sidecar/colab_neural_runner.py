#!/usr/bin/env python3
"""Colab Pro Remote GPU Runner for Wiel 3D Studio.

Executed inside a Google Colab Pro GPU runtime (T4 16 GB or L4 24 GB) provisioned by an AI
agent via `google-colab-cli` / `colab-cli-mcp`.

Commercial-safe default models:
- NVIDIA L4 (24 GB VRAM) / A100: `microsoft/TRELLIS.2-4B` (MIT)
- NVIDIA T4 (16 GB VRAM): `VAST-AI-Research/TripoSG` (MIT) + `huanngzh/MV-Adapter` (Apache-2.0)

Usage inside Colab:
    python colab_neural_runner.py --bay lapd_cruiser --image ref.png --out /content/lapd_cruiser.glb
"""

import argparse
import json
import os
import sys
import time


def detect_gpu() -> dict:
    try:
        import torch  # type: ignore

        if not torch.cuda.is_available():
            return {"cuda": False, "name": None, "vram_gb": 0.0}
        name = torch.cuda.get_device_name(0)
        vram = round(torch.cuda.get_device_properties(0).total_memory / (1024**3), 2)
        return {"cuda": True, "name": name, "vram_gb": vram}
    except Exception as exc:
        return {"cuda": False, "name": None, "vram_gb": 0.0, "error": str(exc)}


def select_backend(vram_gb: float, requested: str) -> str:
    if requested != "auto":
        return requested
    if vram_gb >= 22.0:
        return "trellis2"
    if vram_gb >= 12.0:
        return "triposg"
    return "insufficient_vram"


def run_pipeline(bay: str, image_path: str, out_glb: str, backend: str) -> dict:
    t0 = time.time()
    gpu = detect_gpu()
    chosen = select_backend(gpu.get("vram_gb", 0.0), backend)
    if not gpu.get("cuda"):
        return {
            "ok": False,
            "error": "No CUDA GPU detected. Provision a Colab T4 (16 GB) or L4 (24 GB) runtime.",
            "gpu": gpu,
        }
    if chosen == "insufficient_vram":
        return {
            "ok": False,
            "error": f"GPU {gpu['name']} has {gpu['vram_gb']} GB VRAM; need >= 12 GB (T4/L4).",
            "gpu": gpu,
        }

    if chosen == "trellis2":
        # Commercial-safe MIT pipeline: microsoft/TRELLIS.2-4B (O-Voxel + PBR + Opacity)
        try:
            from PIL import Image  # type: ignore
            from trellis2.pipelines import Trellis2ImageTo3DPipeline  # type: ignore

            pipe = Trellis2ImageTo3DPipeline.from_pretrained("microsoft/TRELLIS.2-4B")
            pipe.cuda()
            img = Image.open(image_path).convert("RGBA")
            outputs = pipe.run(img, seed=42)
            mesh = outputs["mesh"][0]
            mesh.export(out_glb)
            return {
                "ok": True,
                "bay": bay,
                "backend": "trellis2",
                "gpu": gpu,
                "out_glb": os.path.abspath(out_glb),
                "elapsed_s": round(time.time() - t0, 2),
            }
        except ImportError as exc:
            return {
                "ok": False,
                "backend": "trellis2",
                "gpu": gpu,
                "error": f"Missing package ({exc}). Install TRELLIS.2 in Colab before running.",
                "install_hint": "git clone https://github.com/microsoft/TRELLIS.2 && pip install -e TRELLIS.2",
            }

    if chosen == "triposg":
        # Commercial-safe MIT pipeline: VAST-AI-Research/TripoSG (runs comfortably on Colab T4 16 GB)
        try:
            from PIL import Image  # type: ignore
            from triposg.pipelines.pipeline_triposg import TripoSGPipeline  # type: ignore

            pipe = TripoSGPipeline.from_pretrained("VAST-AI-Research/TripoSG").to("cuda")
            img = Image.open(image_path).convert("RGB")
            mesh = pipe(image=img, num_inference_steps=50, guidance_scale=7.0).meshes[0]
            mesh.export(out_glb)
            return {
                "ok": True,
                "bay": bay,
                "backend": "triposg",
                "gpu": gpu,
                "out_glb": os.path.abspath(out_glb),
                "elapsed_s": round(time.time() - t0, 2),
            }
        except ImportError as exc:
            return {
                "ok": False,
                "backend": "triposg",
                "gpu": gpu,
                "error": f"Missing package ({exc}). Install TripoSG in Colab before running.",
                "install_hint": "git clone https://github.com/VAST-AI-Research/TripoSG && pip install -r TripoSG/requirements.txt",
            }

    return {"ok": False, "error": f"Unknown backend '{chosen}'", "gpu": gpu}


def main() -> None:
    parser = argparse.ArgumentParser(description="Wiel 3D Studio Colab Pro Neural Runner")
    parser.add_argument("--bay", required=True, help="Target showcase bay ID (e.g. lapd_cruiser)")
    parser.add_argument("--image", required=True, help="Reference photo path inside Colab")
    parser.add_argument("--out", required=True, help="Output .glb path inside Colab")
    parser.add_argument("--backend", default="auto", choices=["auto", "trellis2", "triposg"])
    args = parser.parse_args()
    res = run_pipeline(args.bay, args.image, args.out, args.backend)
    print(json.dumps(res, indent=2))
    sys.exit(0 if res.get("ok") else 1)


if __name__ == "__main__":
    main()
