//! Offline agent-searchable CLI documentation (`wiel_studio docs ls|find|cat|schema`).

use crate::ir;

pub struct DocEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}

pub const DOCS: &[DocEntry] = &[
    DocEntry {
        id: "overview",
        title: "Wiel 3D Studio Overview",
        body: "Wiel 3D Studio (`wiel_studio`) is a standalone, agent-first Rust 3D asset compiler and \
headless wgpu validator. It produces clean, multi-part glTF 2.0 (.glb) assets with real-world meter \
scale (+Y up, +Z forward, grounded at Y=0), PBR materials including transmissive glass, mechanical \
and skeletal rigs, and opt-in C17 XPBD soft-tissue zones (disabled by default).",
    },
    DocEntry {
        id: "commands",
        title: "CLI Commands Reference",
        body: "Commands:\n\
  wiel_studio [--export-dir <dir>]                 Launch interactive egui+wgpu Studio window\n\
  wiel_studio doctor                               JSON check of headless wgpu GPU + Python/CUDA sidecar\n\
  wiel_studio rpc                                  Line-delimited stdio JSON-RPC 2.0 agent server\n\
  wiel_studio mcp                                  Native Model Context Protocol (MCP) stdio server\n\
  wiel_studio docs ls|find|cat|schema              Offline docs & asset_ir.schema.json (schemars 1.0)\n\
  wiel_studio init <bay> --out <ir.json>           Generate editable AssetIr JSON with auto-rig\n\
  wiel_studio build <ir.json> --out <out.glb>      Compile AssetIr JSON into binary .glb\n\
  wiel_studio inspect <in.glb>                     Inspect nodes, materials, extensions, bounds & Y=0\n\
  wiel_studio preset <ir.json> --preset <name>     Apply factory_new|patrol_worn|battle_damaged preset\n\
  wiel_studio rig-hard-surface <ir.json>           Infer wheel/door/rotor/slide pivots & joints\n\
  wiel_studio bake --out-dir <dir> [--preset P]    Run wgpu compute Material Graph (albedo/ORM/normal)\n\
  wiel_studio animate <bay|ir> --clip C --out G    Export .glb with glTF 2.0 Motion DSL animation channels\n\
  wiel_studio export-chr <bay|ir> --out <chr.json> Retarget humanoid to wiel-engine 13-bone .chr skeleton\n\
  wiel_studio sculpt <file.json> --out <dir>       Kit (.glb + .txt) or person (.chr + .tex) on the CPU alone\n\
  wiel_studio sidecar-status                       Query optional Python/CUDA neural worker\n\
  wiel_studio export-sample <bay> [--preset P]     Pack a hero sample .glb directly to export-dir\n\
  wiel_studio project-texture --mesh G --image I --out O  Project photo albedo + COLOR_0 + normals onto .glb\n\
  wiel_studio validate-and-render <in.glb> --mode shaded|wireframe|normals|silhouette|uv|all\n\
                                                   Render 6-view diagnostic sheet(s) + JSON QA report",
    },
    DocEntry {
        id: "sculpt",
        title: "Sculpt: Models From JSON on the CPU Alone",
        body: "`wiel_studio sculpt <file.json> --out <dir> [--name N] [--size N]` needs no GPU and no neural network.\n\
A file has `name`, `kind`, `curves`, `fields`, `looks`, `parts` and, for a kit, `plan`:\n\
  kind kit      .glb with a node per moving part and colors in its vertices, and a .txt plan of its doors,\n\
                panes, wheels, solid boxes and lights (the format of tools/blender-lab/README.md in wiel-rts)\n\
  kind person   .chr (3 levels of detail, 13 bones, 29,800 triangles at most) and .tex (two atlases)\n\
  fields        distance fields made of shapes: ball, limb, brick, rod, slab, join, meet, carve, grow, shell,\n\
                both, place, relief, formula, thread, mesh, cached and use\n\
  looks         a color and layers over it; each layer has a mask, which is an expression of the point (x y z),\n\
                its normal (nx ny nz) and its place in the part (lx ly lz)\n\
  parts         a source (field, cloth, mesh, box, lathe, tube, prism, text), a look, a material and a node\n\
Expressions know noise, line, step, clamp, every, star, text and the named curves. Parts are kept in \
target/studio-models/cache, so a second run only makes what changed. tools/studio-models in wiel-rts writes \
these files with Python: start from its README and its taxi.py.",
    },
    DocEntry {
        id: "bays",
        title: "8 Hero Showcase Bays & Scale Contracts",
        body: "Live hot-reload bays in wiel-rts MODEL SHOWCASE (assets/studio/<id>.glb):\n\
  0: lapd_officer_f  (Human, ~1.70 m H)\n\
  1: us_sheriff_m    (Human, ~1.82 m H)\n\
  2: brown_horse     (Animal, ~1.60 m withers / 2.40 m L)\n\
  3: lapd_cruiser    (Vehicle, ~4.95 m L x 1.92 m W, clearcoat + glass IOR 1.52)\n\
  4: uh1_huey        (Aircraft, ~12.7 m hull / 14.6 m rotor, polycarbonate IOR 1.58)\n\
  5: revolver        (Firearm, ~0.28 m L)\n\
  6: desert_eagle    (Firearm, ~0.27 m L)\n\
  7: shotgun         (Firearm, ~1.02 m L)",
    },
    DocEntry {
        id: "materials",
        title: "Material Mapping & PBR Glass Extensions",
        body: "Studio .glb exports use standard glTF 2.0 PBR plus KHR_materials_transmission, \
KHR_materials_ior, and KHR_materials_volume for transparent automotive/aircraft glass. When hot-reloaded \
into wiel-rts (v0.1.11), material names map deterministically to engine shaders: MAT_PLAIN, MAT_GUNMETAL, \
MAT_ANODIZED, MAT_MOLDED, MAT_TWILL, MAT_GLOW, and MAT_GLAZED_CERAMIC.",
    },
    DocEntry {
        id: "soft_tissue",
        title: "Opt-In Soft-Tissue Physics (Default OFF)",
        body: "Every mesh region starts Rigid (zero simulation cost). Agents explicitly opt in via \
SoftTissueZone in AssetIr (enabled: true, mode: chain | jiggle_bone | soft_volume) with stiffness, \
damping, mass_kg, max_stretch, gravity_scale, inertia_transfer, and wind_scale. Exported in glTF \
extras.wiel_physics for live C17 XPBD runtime simulation or baked offline into keyframes.",
    },
    DocEntry {
        id: "colab",
        title: "Google Colab Pro Remote GPU Workflow (T4/L4 via CLI/MCP)",
        body: "When local CUDA is unavailable, agents can offload neural 3D generation to Google Colab Pro \
(100 Compute Units/month) via `google-colab-cli` and `uvx colab-cli-mcp`:\n\
  1. Provision GPU runtime: prefer NVIDIA T4 (16 GB VRAM, lowest CU burn) for TripoSG / MV-Adapter / \
GeoSAM2 / HoloPart / Marigold-IID, or NVIDIA L4 (24 GB VRAM) for TRELLIS.2-4B.\n\
  2. Upload `crates/wiel_studio/sidecar/colab_neural_runner.py` and the reference photo to `/content/`.\n\
  3. Run: `python /content/colab_neural_runner.py --bay <bay> --image /content/ref.png --out /content/<bay>.glb`.\n\
  4. Download `/content/<bay>.glb` to `assets/studio/<bay>.glb` (MODEL SHOWCASE hot-reloads in <=0.5 s).\n\
  5. Immediately validate locally with `wiel_studio validate-and-render assets/studio/<bay>.glb --mode all`.\n\
  6. Always shut down/terminate the Colab GPU runtime immediately after download to conserve Compute Units.",
    },
];

pub fn list() -> Vec<(&'static str, &'static str)> {
    DOCS.iter().map(|d| (d.id, d.title)).collect()
}

pub fn find(query: &str) -> Vec<&'static DocEntry> {
    let q = query.to_ascii_lowercase();
    DOCS.iter()
        .filter(|d| {
            d.id.to_ascii_lowercase().contains(&q)
                || d.title.to_ascii_lowercase().contains(&q)
                || d.body.to_ascii_lowercase().contains(&q)
        })
        .collect()
}

pub fn cat(id: &str) -> Option<&'static DocEntry> {
    DOCS.iter().find(|d| d.id.eq_ignore_ascii_case(id))
}

pub fn schema_json() -> Result<String, serde_json::Error> {
    ir::generate_schema_json()
}
