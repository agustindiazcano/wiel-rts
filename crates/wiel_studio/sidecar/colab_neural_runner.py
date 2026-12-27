#!/usr/bin/env python3
"""Colab Pro Remote GPU Runner for Wiel 3D Studio.

Executed inside a Google Colab Pro GPU runtime (T4 16 GB or L4 24 GB) provisioned by an AI
agent via `google-colab-cli` / `colab-cli-mcp`.

Commercial-safe default models:
- NVIDIA L4 (24 GB VRAM) / A100: `microsoft/TRELLIS.2-4B` (MIT) — native 360 deg PBR + opacity
- NVIDIA T4 (16 GB VRAM): `VAST-AI/TripoSG` (MIT) + optional `--texture-360` via
  `huanngzh/MV-Adapter` (Apache-2.0) multi-view 6-view texture baking

IMPORTANT COST RULE:
Always terminate Colab runtimes (`colab stop --all`) immediately after downloading the output
`.glb` to preserve Colab Pro Compute Units.

Usage inside Colab:
    # Geometry / full PBR generation:
    python colab_neural_runner.py --bay lapd_cruiser --image ref.png --out /content/lapd_cruiser.glb

    # Full 360-degree multi-view neural texturing (characters, cars, helicopters):
    python colab_neural_runner.py --bay lapd_cruiser --image ref.png --out /content/lapd_cruiser.glb --texture-360
    python colab_neural_runner.py --bay lapd_officer_f --image ref.png --mesh /content/raw.glb --out /content/textured.glb --texture-360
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


def select_backend(vram_gb: float, requested: str, texture_360: bool = False) -> str:
    if requested != "auto":
        return requested
    if vram_gb >= 22.0:
        return "trellis2"
    if vram_gb >= 12.0:
        return "mv_adapter" if texture_360 else "triposg"
    return "insufficient_vram"


def _run_trellis2(bay: str, image_path: str, out_glb: str, gpu: dict, t0: float, texture_360: bool) -> dict:
    """Commercial-safe MIT pipeline: microsoft/TRELLIS.2-4B (O-Voxel + full 360 PBR + Opacity)."""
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
            "texture_360": True if texture_360 else True,
            "gpu": gpu,
            "out_glb": os.path.abspath(out_glb),
            "elapsed_s": round(time.time() - t0, 2),
            "reminder": "Run `colab stop --all` after downloading the .glb to save Compute Units.",
        }
    except ImportError as exc:
        return {
            "ok": False,
            "backend": "trellis2",
            "gpu": gpu,
            "error": f"Missing package ({exc}). Install TRELLIS.2 in Colab before running.",
            "install_hint": "git clone https://github.com/microsoft/TRELLIS.2 && pip install -e TRELLIS.2",
        }


def _run_triposg_geometry(image_path: str, out_glb: str) -> None:
    """Generate clean untextured 3D geometry on T4 16 GB using VAST-AI/TripoSG (MIT)."""
    from PIL import Image  # type: ignore
    from triposg.pipelines.pipeline_triposg import TripoSGPipeline  # type: ignore

    pipe = TripoSGPipeline.from_pretrained("VAST-AI/TripoSG").to("cuda")
    img = Image.open(image_path).convert("RGB")
    mesh = pipe(image=img, num_inference_steps=50, guidance_scale=7.0).meshes[0]
    mesh.export(out_glb)


def _run_mv_adapter_texture360(
    bay: str,
    image_path: str,
    mesh_path: str | None,
    out_glb: str,
    prompt: str | None,
    gpu: dict,
    t0: float,
) -> dict:
    """Full 360-degree multi-view neural texturing on T4 (16 GB) or L4 (24 GB) via MV-Adapter (Apache-2.0).

    If `--mesh` is omitted, first synthesizes geometry with `VAST-AI/TripoSG`, frees VRAM, then
    runs 6-view consistent `huanngzh/MV-Adapter` texture generation and UV-bakes a 1024x1024
    albedo atlas onto the `.glb` for characters, vehicles, and aircraft.
    """
    work_mesh = mesh_path
    if not work_mesh:
        work_mesh = os.path.splitext(out_glb)[0] + "_raw_geom.glb"
        try:
            _run_triposg_geometry(image_path, work_mesh)
        except ImportError as exc:
            return {
                "ok": False,
                "backend": "mv_adapter",
                "gpu": gpu,
                "error": f"Missing TripoSG for initial geometry ({exc}). Pass --mesh <in.glb> or install TripoSG.",
                "install_hint": "git clone https://github.com/VAST-AI-Research/TripoSG && pip install -r TripoSG/requirements.txt",
            }
        # Free TripoSG weights before loading MV-Adapter on 16 GB T4
        try:
            import gc
            import torch  # type: ignore

            gc.collect()
            torch.cuda.empty_cache()
        except Exception:
            pass

    try:
        from PIL import Image  # type: ignore
        from mvadapter.pipelines.pipeline_texture import ModulatedTexturePipeline  # type: ignore

        text_prompt = prompt or f"photorealistic {bay.replace('_', ' ')}, PBR studio lighting, crisp details"
        pipe = ModulatedTexturePipeline.from_pretrained(
            "huanngzh/mv-adapter",
            subfolder="i2mv_sdxl",
        ).to("cuda")
        ref_img = Image.open(image_path).convert("RGB")
        result = pipe(
            mesh_path=work_mesh,
            reference_image=ref_img,
            prompt=text_prompt,
            num_views=6,
            texture_resolution=1024,
            seed=42,
        )
        result.export(out_glb)
        return {
            "ok": True,
            "bay": bay,
            "backend": "mv_adapter",
            "texture_360": True,
            "views": 6,
            "texture_resolution": 1024,
            "source_mesh": os.path.abspath(work_mesh),
            "gpu": gpu,
            "out_glb": os.path.abspath(out_glb),
            "elapsed_s": round(time.time() - t0, 2),
            "reminder": "Run `colab stop --all` after downloading the .glb to save Compute Units.",
        }
    except ImportError as exc:
        return {
            "ok": False,
            "backend": "mv_adapter",
            "texture_360": True,
            "gpu": gpu,
            "error": f"Missing MV-Adapter package ({exc}). Install MV-Adapter in Colab before running --texture-360.",
            "install_hint": (
                "git clone https://github.com/huanngzh/MV-Adapter && "
                "pip install -r MV-Adapter/requirements.txt && pip install -e MV-Adapter"
            ),
            "fallback_tip": "Or provision a Colab L4 (24 GB) runtime for native 360 PBR via microsoft/TRELLIS.2-4B.",
        }


def run_pipeline(
    bay: str,
    image_path: str,
    out_glb: str,
    backend: str,
    texture_360: bool = False,
    mesh_path: str | None = None,
    prompt: str | None = None,
) -> dict:
    t0 = time.time()
    gpu = detect_gpu()
    chosen = select_backend(gpu.get("vram_gb", 0.0), backend, texture_360=texture_360)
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
        return _run_trellis2(bay, image_path, out_glb, gpu, t0, texture_360)

    if chosen == "mv_adapter" or (texture_360 and chosen == "triposg"):
        return _run_mv_adapter_texture360(bay, image_path, mesh_path, out_glb, prompt, gpu, t0)

    if chosen == "triposg":
        try:
            _run_triposg_geometry(image_path, out_glb)
            return {
                "ok": True,
                "bay": bay,
                "backend": "triposg",
                "texture_360": False,
                "gpu": gpu,
                "out_glb": os.path.abspath(out_glb),
                "elapsed_s": round(time.time() - t0, 2),
                "reminder": "Run `colab stop --all` after downloading the .glb to save Compute Units.",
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
    parser.add_argument(
        "--backend",
        default="auto",
        choices=["auto", "trellis2", "triposg", "mv_adapter"],
        help="Neural backend (auto picks TRELLIS.2 on L4 24GB+, MV-Adapter/TripoSG on T4 16GB)",
    )
    parser.add_argument(
        "--texture-360",
        action="store_true",
        help="Enable full 360-degree multi-view neural texturing (TRELLIS.2 on L4 or MV-Adapter on T4)",
    )
    parser.add_argument(
        "--mesh",
        default=None,
        help="Optional existing untextured .glb to texture with --texture-360 (skips TripoSG geometry pass)",
    )
    parser.add_argument(
        "--prompt",
        default=None,
        help="Optional text prompt guiding MV-Adapter 360-degree multi-view texturing",
    )
    args = parser.parse_args()
    res = run_pipeline(
        args.bay,
        args.image,
        args.out,
        args.backend,
        texture_360=args.texture_360,
        mesh_path=args.mesh,
        prompt=args.prompt,
    )
    print(json.dumps(res, indent=2))
    sys.exit(0 if res.get("ok") else 1)


if __name__ == "__main__":
    main()
