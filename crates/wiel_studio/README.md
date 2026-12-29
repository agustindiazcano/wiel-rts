# Wiel 3D Studio (`wiel_studio`)

Standalone, agent-first 3D asset compiler, headless `wgpu` validator, WGSL compute PBR baker, and interactive `egui` studio in Rust. Designed from day 1 with **zero Cargo dependency on `wiel_rts` or `wiel_engine`** so it can be extracted cleanly into its own Git repository.

## Features
- **Declarative Asset IR (`asset_ir.schema.json`)**: `serde` + `schemars 1.0` schema covering multi-part hierarchies, curved procedural primitives (`ParametricLoft`, `ParametricLathe`, `ParametricCapsule`, `ParametricFrustum`), BSP CSG booleans (`CsgOp`), smooth Loop subdivision (`Subdivided`), glTF 2.0 glass PBR (`KHR_materials_transmission`, `ior`, `volume`), mechanical/skeletal rigs, and opt-in C17 XPBD `SoftTissueZone` (disabled by default).
- **Agent-First Surfaces**:
  - `wiel_studio doctor`: JSON GPU (`wgpu` DX12/Vulkan) & Python/CUDA sidecar check.
  - `wiel_studio docs ls|find|cat|schema`: offline searchable docs & JSON schema emitter.
  - `wiel_studio rpc`: line-delimited stdio JSON-RPC 2.0 server.
  - `wiel_studio mcp`: native Model Context Protocol (MCP) stdio server (`initialize`, `tools/list`, `tools/call`). Its `map_*` tools change the map that is open in the editor of the game: see [docs/MAP_AGENT.md](../../docs/MAP_AGENT.md).
- **Sculptor on the CPU alone**:
  - `wiel_studio sculpt <file.json> --out <dir>` makes vehicles with doors and glass (`.glb` + plan) and textured, skinned people (`.chr` + `.tex`) out of distance fields, draped cloth and painted layers, without a graphics card. Format: `wiel_studio docs cat sculpt`; examples: `tools/studio-models`.
- **Headless `wgpu` QA & Two-Pass Glass Renderer**:
  - `wiel_studio validate-and-render <in.glb> --mode shaded|wireframe|normals|silhouette|uv|all`
  - Renders 6-view turnaround contact sheets with embedded `baseColorTexture` sampling and two-pass Fresnel transmissive glass, plus deterministic JSON metrics (manifold, non-manifold/boundary edges, outward normals, real-world meter scale, `Y = 0` grounding).
- **WGSL Compute Layered PBR Material Graph Baker**:
  - `wiel_studio bake --stem lapd_door --preset patrol_worn --out-dir <dir>` evaluates wear, dirt, damage, wetness, OBB decals, and Sobel height-to-normal on GPU (`albedo.png`, `orm.png`, `normal.png`).
- **Universal Motion DSL + C17 XPBD Soft-Tissue + 13-Bone `.chr` Retargeter**:
  - `wiel_studio animate <bay|ir> --clip <name> --out <out.glb>` packs real glTF 2.0 `animations` channels and opt-in C17 `wk_soft_step` secondary physics.
  - `wiel_studio export-chr <bay|ir> --out <chr.json>` retargets humanoids to `wiel-engine`'s canonical 13-bone skeleton.
- **Interactive Studio UI (`egui` + `wgpu`)**:
  - Run `wiel_studio --export-dir assets/studio` (or click `3D STUDIO` in `wiel-rts`) for live PBR sliders, GPU texture embedding, inline 6-view preview, and `<0.5 s` hot-reload into `MODEL SHOWCASE`.

## Build & Test
```sh
cargo build --profile iter -p wiel_studio
cargo test --profile iter -p wiel_studio
```

## Standalone Repository Extraction
Because `crates/wiel_studio` has zero dependencies on the parent repo, extracting it into its own Git repository is a single command:
```sh
git subtree split --prefix=crates/wiel_studio -b wiel-studio-standalone
```
