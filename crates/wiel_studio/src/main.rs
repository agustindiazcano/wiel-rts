//! `wiel_studio`: standalone agent-first Rust 3D asset compiler, validator, JSON-RPC 2.0 server,
//! and interactive studio.

mod anim;
mod chr;
mod doctor;
mod docs;
mod geom;
mod glb;
mod gui;
mod ir;
mod map_tools;
mod matgraph;
mod mcp;
mod mesh_ops;
mod render;
mod repair;
mod rig;
mod rpc;
mod sculpt;
mod sidecar;
mod soft_tissue;
mod texture;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::ir::AssetIr;
use crate::render::{inspect_glb, validate_and_render_all, validate_and_render_mode, RenderMode};
use crate::rig::{apply_wear_preset, auto_rig_hard_surface, WearPreset};

#[derive(Parser)]
#[command(name = "wiel_studio", version, about = "Agent-first 3D asset compiler and headless wgpu validator")]
struct Cli {
    /// Directory where exported `.glb` assets are written for live hot-reload in `MODEL SHOWCASE`.
    #[arg(long, default_value = "assets/studio")]
    export_dir: PathBuf,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Check headless wgpu adapter (DX12/Vulkan) and optional Python/CUDA sidecar as JSON.
    Doctor,
    /// Offline searchable CLI documentation and Asset IR JSON Schema generation.
    Docs {
        #[command(subcommand)]
        action: DocsAction,
    },
    /// Start the line-delimited stdio JSON-RPC 2.0 agent server.
    Rpc,
    /// Start the native Model Context Protocol (MCP) stdio server for AI agents.
    Mcp,
    /// Initialize an editable `AssetIr` JSON file for one of the 8 hero bays.
    Init {
        bay: String,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value = "factory_new")]
        preset: String,
    },
    /// Compile an `AssetIr` JSON file into a binary `.glb`.
    Build {
        ir: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Make a model from a sculpt JSON file on the CPU alone (no GPU, no neural network): a kit (`.glb` and
    /// `.txt`) or a person (`.chr` and `.tex`). See `docs cat sculpt`.
    Sculpt {
        file: PathBuf,
        /// Folder of the results.
        #[arg(long)]
        out: PathBuf,
        /// Name of the results, without extension (the one of the JSON file if it is not given).
        #[arg(long)]
        name: Option<String>,
        /// Texture size of a person, for quick tries.
        #[arg(long)]
        size: Option<usize>,
    },
    /// Inspect a `.glb` file deterministically (nodes, materials, extensions, bounds, Y=0).
    Inspect { input: PathBuf },
    /// Apply a material wear preset (`factory_new`, `patrol_worn`, `battle_damaged`) to an `AssetIr` JSON.
    Preset {
        ir: PathBuf,
        #[arg(long)]
        preset: String,
        /// Optional `.glb` path to immediately re-export after applying the preset.
        #[arg(long)]
        out_glb: Option<PathBuf>,
    },
    /// Run pure-Rust deterministic hard-surface auto-rigging (wheels, doors, rotors, gun slides/cylinders).
    RigHardSurface { ir: PathBuf },
    /// Evaluate the WGSL compute Layered PBR Material Graph (albedo, ORM, Sobel normal + optional OBB LAPD decal).
    Bake {
        /// Output filename stem (e.g., `lapd_door`).
        #[arg(long, default_value = "lapd_door")]
        stem: String,
        /// Material wear preset (`factory_new`, `patrol_worn`, `battle_damaged`).
        #[arg(long, default_value = "patrol_worn")]
        preset: String,
        /// Enable OBB-projected LAPD shield & stripe decal.
        #[arg(long, default_value_t = true)]
        decal: bool,
        /// Texture resolution in pixels (`64..2048`).
        #[arg(long, default_value_t = 512)]
        size: u32,
        /// Output directory for `albedo.png`, `orm.png`, `normal.png`.
        #[arg(long)]
        out_dir: PathBuf,
    },
    /// Query the optional lazy Python/CUDA neural sidecar capabilities as JSON.
    SidecarStatus,
    /// Synthesize a Declarative Motion DSL clip and export a rigged/animated `.glb`.
    Animate {
        /// Bay ID or path to an `.ir.json` file.
        source: String,
        /// Motion DSL clip (`vehicle_patrol`, `huey_flight`, `revolver_fire`, `deagle_fire`, `shotgun_pump`, `quadruped_gallop`, `humanoid_idle`).
        #[arg(long)]
        clip: String,
        /// Output `.glb` path containing real glTF 2.0 animation channels.
        #[arg(long)]
        out: PathBuf,
    },
    /// Retarget a humanoid asset to `wiel-engine`'s canonical 13-bone `.chr` skeleton.
    ExportChr {
        /// Bay ID (`lapd_officer_f`, `us_sheriff_m`) or path to an `.ir.json`.
        source: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Build and pack a deterministic multi-part sample `.glb` for one of the 8 showcase bays.
    ExportSample {
        /// Bay ID (`lapd_officer_f`, `us_sheriff_m`, `brown_horse`, `lapd_cruiser`, `uh1_huey`, `revolver`, `desert_eagle`, `shotgun`).
        bay: String,
        /// Optional wear preset (`factory_new`, `patrol_worn`, `battle_damaged`).
        #[arg(long, default_value = "factory_new")]
        preset: String,
        /// Bake and embed GPU PBR albedo texture (`baseColorTexture` PNG) inside the `.glb`.
        #[arg(long, default_value_t = false)]
        embed_pbr: bool,
        /// Output `.glb` path (defaults to `<export-dir>/<bay>.glb`).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Project a reference photo onto an untextured `.glb` mesh (writes smooth NORMAL, TEXCOORD_0,
    /// linear COLOR_0 for vertex-color engines, and an embedded PNG baseColorTexture).
    ProjectTexture {
        /// Input untextured `.glb` path.
        #[arg(long)]
        mesh: PathBuf,
        /// Reference studio image (`.png` or `.jpg`).
        #[arg(long)]
        image: PathBuf,
        /// Output textured `.glb` path.
        #[arg(long)]
        out: PathBuf,
        /// glTF material name (e.g. `gunmetal_steel`, `molded_grip`).
        #[arg(long, default_value = "gunmetal_steel")]
        material_name: String,
        /// Metallic factor (`0.0..1.0`).
        #[arg(long, default_value_t = 0.48)]
        metallic: f32,
        /// Roughness factor (`0.04..1.0`).
        #[arg(long, default_value_t = 0.36)]
        roughness: f32,
        /// Flip horizontal U projection relative to automatic alignment.
        #[arg(long, default_value_t = false)]
        flip_u: bool,
        /// Maximum embedded texture dimension in pixels.
        #[arg(long, default_value_t = 512)]
        size: u32,
        /// Run pure-Rust manifold mesh repair (weld vertices, remove degenerates/non-manifold edges, ground Y=0) before packing.
        #[arg(long, default_value_t = false)]
        repair: bool,
    },
    /// Clean and repair an external or neural `.glb` mesh into a watertight, Y=0 grounded manifold (0 VRAM, pure Rust).
    Repair {
        /// Input `.glb` path.
        #[arg(long)]
        mesh: PathBuf,
        /// Output repaired `.glb` path.
        #[arg(long)]
        out: PathBuf,
        /// Spatial vertex welding tolerance in meters.
        #[arg(long, default_value_t = 0.00015)]
        weld_tol: f32,
        /// Keep original Y offset instead of grounding to Y=0.
        #[arg(long, default_value_t = false)]
        no_ground: bool,
    },
    /// Validate a `.glb` deterministically and render 6-view turnaround PNG(s) via headless wgpu.
    #[command(alias = "validate_and_render")]
    ValidateAndRender {
        /// Input `.glb` path.
        input: PathBuf,
        /// Diagnostic render mode: `shaded`, `wireframe`, `normals`, `silhouette`, `uv`, or `all`.
        #[arg(long, default_value = "shaded")]
        mode: String,
        /// Output 6-view contact-sheet `.png` path (used when `--mode != all`).
        #[arg(long)]
        out_png: Option<PathBuf>,
        /// Output directory for all 5 diagnostic sheets (used when `--mode all`).
        #[arg(long)]
        out_dir: Option<PathBuf>,
        /// Optional path to write the JSON QA report.
        #[arg(long)]
        out_json: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum DocsAction {
    /// List available offline documentation topics.
    Ls,
    /// Search offline documentation topics by keyword.
    Find { query: String },
    /// Print an offline documentation topic by ID.
    Cat { id: String },
    /// Emit `asset_ir.schema.json` generated by `schemars 1.0`.
    Schema {
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        None => gui::run_gui(cli.export_dir),
        Some(Commands::Doctor) => {
            let report = doctor::run_doctor();
            serde_json::to_string_pretty(&report)
                .map_err(|e| e.to_string())
                .map(|s| println!("{s}"))
        }
        Some(Commands::Rpc) => rpc::run_stdio_rpc(),
        Some(Commands::Mcp) => mcp::run_mcp_stdio(),
        Some(Commands::Docs { action }) => match action {
            DocsAction::Ls => {
                for (id, title) in docs::list() {
                    println!("{id:<14} {title}");
                }
                Ok(())
            }
            DocsAction::Find { query } => {
                let hits = docs::find(&query);
                if hits.is_empty() {
                    println!("No docs matching '{query}'.");
                } else {
                    for d in hits {
                        println!("{:<14} {}", d.id, d.title);
                    }
                }
                Ok(())
            }
            DocsAction::Cat { id } => match docs::cat(&id) {
                Some(d) => {
                    println!("# {}\n\n{}", d.title, d.body);
                    Ok(())
                }
                None => Err(format!("unknown doc topic '{id}'")),
            },
            DocsAction::Schema { out } => docs::schema_json()
                .map_err(|e| e.to_string())
                .and_then(|json| {
                    if let Some(path) = out {
                        if let Some(parent) = path.parent() {
                            if !parent.as_os_str().is_empty() {
                                let _ = std::fs::create_dir_all(parent);
                            }
                        }
                        std::fs::write(&path, &json).map_err(|e| format!("write {}: {e}", path.display()))?;
                        println!("Wrote {}", path.display());
                    } else {
                        println!("{json}");
                    }
                    Ok(())
                }),
        },
        Some(Commands::Init { bay, out, preset }) => {
            let p = WearPreset::from_name(&preset).ok_or_else(|| format!("unknown preset '{preset}'"))?;
            let mut ir = glb::sample_ir_for_bay(&bay);
            apply_wear_preset(&mut ir, p);
            let rig = auto_rig_hard_surface(&mut ir);
            if let Some(parent) = out.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            let text = serde_json::to_string_pretty(&ir).map_err(|e| e.to_string())?;
            std::fs::write(&out, text).map_err(|e| format!("write {}: {e}", out.display()))?;
            println!(
                "{}",
                serde_json::json!({
                    "ok": true,
                    "path": out.display().to_string(),
                    "preset": p.label(),
                    "parts": ir.parts.len(),
                    "bones": rig.bones.len()
                })
            );
            Ok(())
        }
        Some(Commands::Build { ir, out }) => {
            let text = std::fs::read_to_string(&ir).map_err(|e| format!("read {}: {e}", ir.display()))?;
            let asset: AssetIr = serde_json::from_str(&text).map_err(|e| format!("parse ir: {e}"))?;
            glb::export_ir_file(&asset, &out).map(|bytes| {
                println!(
                    "{}",
                    serde_json::json!({ "ok": true, "bytes": bytes, "path": out.display().to_string() })
                );
            })
        }
        Some(Commands::Sculpt { file, out, name, size }) => sculpt::read(&file).and_then(|mut m| {
            m.ir.size = size.unwrap_or(m.ir.size);
            let stem = name.unwrap_or_else(|| file.file_name().map_or("model".into(), |n| n.to_string_lossy().split('.').next().unwrap_or("model").to_string()));
            std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
            match m.ir.kind {
                sculpt::Kind::Kit => sculpt::kit::write(&m, &out, &stem),
                sculpt::Kind::Person => sculpt::person::write(&m, &out, &stem),
            }?;
            println!("{}", serde_json::json!({ "ok": true, "name": m.ir.name, "parts": m.parts.len(), "path": out.join(&stem).display().to_string() }));
            Ok(())
        }),
        Some(Commands::Inspect { input }) => inspect_glb(&input)
            .and_then(|rep| serde_json::to_string_pretty(&rep).map_err(|e| e.to_string()))
            .map(|s| println!("{s}")),
        Some(Commands::Preset { ir, preset, out_glb }) => {
            let p = WearPreset::from_name(&preset).ok_or_else(|| format!("unknown preset '{preset}'"))?;
            let text = std::fs::read_to_string(&ir).map_err(|e| format!("read {}: {e}", ir.display()))?;
            let mut asset: AssetIr = serde_json::from_str(&text).map_err(|e| format!("parse ir: {e}"))?;
            apply_wear_preset(&mut asset, p);
            let out_text = serde_json::to_string_pretty(&asset).map_err(|e| e.to_string())?;
            std::fs::write(&ir, out_text).map_err(|e| format!("write {}: {e}", ir.display()))?;
            if let Some(glb_path) = out_glb {
                glb::export_ir_file(&asset, &glb_path)?;
            }
            println!("{}", serde_json::json!({ "ok": true, "preset": p.label() }));
            Ok(())
        }
        Some(Commands::RigHardSurface { ir }) => {
            let text = std::fs::read_to_string(&ir).map_err(|e| format!("read {}: {e}", ir.display()))?;
            let mut asset: AssetIr = serde_json::from_str(&text).map_err(|e| format!("parse ir: {e}"))?;
            let rig = auto_rig_hard_surface(&mut asset);
            let out_text = serde_json::to_string_pretty(&asset).map_err(|e| e.to_string())?;
            std::fs::write(&ir, out_text).map_err(|e| format!("write {}: {e}", ir.display()))?;
            println!("{}", serde_json::json!({ "ok": true, "bones": rig.bones.len(), "rig": rig }));
            Ok(())
        }
        Some(Commands::Bake { stem, preset, decal, size, out_dir }) => {
            let p = WearPreset::from_name(&preset).ok_or_else(|| format!("unknown preset '{preset}'"))?;
            let res = matgraph::bake_material_graph(
                &stem,
                [0.90, 0.91, 0.92, 1.0],
                [0.06, 0.12, 0.26, 1.0],
                p,
                decal,
                size,
                &out_dir,
            )?;
            println!("{}", serde_json::to_string_pretty(&res).map_err(|e| e.to_string())?);
            Ok(())
        }
        Some(Commands::SidecarStatus) => {
            let val = sidecar::call_sidecar("capabilities", serde_json::json!({}))?;
            println!("{}", serde_json::to_string_pretty(&val).map_err(|e| e.to_string())?);
            Ok(())
        }
        Some(Commands::Animate { source, clip, out }) => {
            let ir = if source.ends_with(".json") && PathBuf::from(&source).is_file() {
                let text = std::fs::read_to_string(&source).map_err(|e| format!("read {source}: {e}"))?;
                serde_json::from_str::<AssetIr>(&text).map_err(|e| format!("parse ir: {e}"))?
            } else {
                let mut ir = glb::sample_ir_for_bay(&source);
                auto_rig_hard_surface(&mut ir);
                ir
            };
            let clip_data = anim::generate_dsl_clip(&ir, &clip)?;
            let bytes = glb::export_ir_with_clips_file(&ir, &[clip_data.clone()], &out)?;
            println!(
                "{}",
                serde_json::json!({
                    "ok": true,
                    "asset": ir.meta.id,
                    "clip": clip_data.name,
                    "duration_s": clip_data.duration_s,
                    "tracks": clip_data.tracks.len(),
                    "bytes": bytes,
                    "path": out.display().to_string(),
                })
            );
            Ok(())
        }
        Some(Commands::ExportChr { source, out }) => {
            let ir = if source.ends_with(".json") && PathBuf::from(&source).is_file() {
                let text = std::fs::read_to_string(&source).map_err(|e| format!("read {source}: {e}"))?;
                serde_json::from_str::<AssetIr>(&text).map_err(|e| format!("parse ir: {e}"))?
            } else {
                glb::sample_ir_for_bay(&source)
            };
            let exported = chr::export_chr_json(&ir, &out)?;
            println!(
                "{}",
                serde_json::json!({
                    "ok": true,
                    "asset": exported.asset_id,
                    "bones": exported.bone_count,
                    "height_m": exported.height_m,
                    "path": out.display().to_string(),
                })
            );
            Ok(())
        }
        Some(Commands::ExportSample { bay, preset, embed_pbr, out }) => {
            let p = WearPreset::from_name(&preset).ok_or_else(|| format!("unknown preset '{preset}'"))?;
            let out_path = out.unwrap_or_else(|| cli.export_dir.join(format!("{bay}.glb")));
            let mut ir = glb::sample_ir_for_bay(&bay);
            apply_wear_preset(&mut ir, p);
            let rig = auto_rig_hard_surface(&mut ir);
            let baked = if embed_pbr && bay == "lapd_cruiser" {
                let dials = match p {
                    WearPreset::FactoryNew => [0.04, 0.02, 0.0, 0.05],
                    WearPreset::PatrolWorn => [0.42, 0.45, 0.08, 0.12],
                    WearPreset::BattleDamaged => [0.85, 0.72, 0.80, 0.18],
                };
                Some(matgraph::bake_albedo_png_bytes(
                    [0.90, 0.91, 0.92, 1.0],
                    [0.06, 0.12, 0.26, 1.0],
                    dials,
                    true,
                    256,
                )?)
            } else {
                None
            };
            let tex_refs: Vec<(&str, &[u8])> = baked
                .as_deref()
                .map(|b| vec![("lapd_white_door_enamel", b)])
                .unwrap_or_default();
            glb::export_ir_full_file(&ir, &[], &tex_refs, &out_path).map(|bytes| {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": true,
                        "bay": ir.meta.id,
                        "preset": p.label(),
                        "bones": rig.bones.len(),
                        "embedded_textures": tex_refs.len(),
                        "bytes": bytes,
                        "path": out_path.display().to_string(),
                    })
                );
            })
        }
        Some(Commands::ProjectTexture {
            mesh,
            image,
            out,
            material_name,
            metallic,
            roughness,
            flip_u,
            size,
            repair,
        }) => {
            let cfg = texture::ProjectTextureConfig {
                material_name,
                metallic,
                roughness,
                flip_u,
                tex_max_dim: size.clamp(64, 2048),
                repair,
            };
            texture::project_reference_texture(&mesh, &image, &out, &cfg).and_then(|rep| {
                let text = serde_json::to_string_pretty(&rep).map_err(|e| e.to_string())?;
                println!("{text}");
                Ok(())
            })
        }
        Some(Commands::Repair { mesh, out, weld_tol, no_ground }) => {
            let cfg = repair::RepairConfig {
                weld_tol,
                ground_y0: !no_ground,
                ..Default::default()
            };
            repair::repair_glb(&mesh, &out, &cfg).and_then(|rep| {
                let text = serde_json::to_string_pretty(&rep).map_err(|e| e.to_string())?;
                println!("{text}");
                Ok(())
            })
        }
        Some(Commands::ValidateAndRender { input, mode, out_png, out_dir, out_json }) => {
            if mode.eq_ignore_ascii_case("all") {
                let dir = out_dir.ok_or("--out-dir is required when --mode all")?;
                validate_and_render_all(&input, &dir).and_then(|(report, sheets)| {
                    let payload = serde_json::json!({
                        "report": report,
                        "sheets": sheets.into_iter().map(|(m, p)| serde_json::json!({ "mode": m, "path": p.display().to_string() })).collect::<Vec<_>>(),
                    });
                    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
                    if let Some(jpath) = out_json {
                        if let Some(parent) = jpath.parent() {
                            if !parent.as_os_str().is_empty() {
                                let _ = std::fs::create_dir_all(parent);
                            }
                        }
                        std::fs::write(&jpath, &text).map_err(|e| format!("write {}: {e}", jpath.display()))?;
                    }
                    println!("{text}");
                    Ok(())
                })
            } else {
                let rm = RenderMode::from_name(&mode)
                    .ok_or_else(|| format!("unknown render mode '{mode}' (use shaded|wireframe|normals|silhouette|uv|all)"))?;
                let png = out_png.ok_or("--out-png is required unless --mode all")?;
                validate_and_render_mode(&input, &png, rm).and_then(|report| {
                    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
                    if let Some(jpath) = out_json {
                        if let Some(parent) = jpath.parent() {
                            if !parent.as_os_str().is_empty() {
                                let _ = std::fs::create_dir_all(parent);
                            }
                        }
                        std::fs::write(&jpath, &text).map_err(|e| format!("write {}: {e}", jpath.display()))?;
                    }
                    println!("{text}");
                    Ok(())
                })
            }
        }
    }
}
