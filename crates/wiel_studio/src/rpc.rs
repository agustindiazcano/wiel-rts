//! Line-delimited stdio JSON-RPC 2.0 server (`wiel_studio rpc`) for zero-overhead AI agent control.
//!
//! Supported methods:
//! - `doctor`
//! - `docs.ls`, `docs.find`, `docs.cat`, `docs.schema`
//! - `asset.init`, `asset.inspect`, `asset.build`, `asset.export_sample`
//! - `mat.apply_preset`
//! - `rig.hard_surface`
//! - `phys.set_tissue`
//! - `validate_and_render`

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::anim::generate_dsl_clip;
use crate::chr::export_chr_json;
use crate::doctor::run_doctor;
use crate::docs;
use crate::glb::{export_ir_file, export_ir_with_clips_file, export_sample_glb, sample_ir_for_bay};
use crate::ir::{AssetIr, SoftTissueMode, SoftTissueZone};
use crate::matgraph::bake_material_graph;
use crate::render::{inspect_glb, validate_and_render_all, validate_and_render_mode, RenderMode};
use crate::repair::{repair_glb, RepairConfig};
use crate::rig::{apply_wear_preset, auto_rig_hard_surface, WearPreset};
use crate::sidecar::call_sidecar;

#[derive(Debug, Deserialize)]
struct RpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    #[serde(default)]
    id: Value,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct RpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<RpcError>,
}

#[derive(Debug, Serialize)]
struct RpcError {
    code: i32,
    message: String,
}

pub fn run_stdio_rpc() -> Result<(), String> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin read: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = handle_line(trimmed);
        let out = serde_json::to_string(&resp).map_err(|e| format!("json encode: {e}"))?;
        writeln!(stdout, "{out}").map_err(|e| format!("stdout write: {e}"))?;
        stdout.flush().map_err(|e| format!("stdout flush: {e}"))?;
    }
    Ok(())
}

fn handle_line(line: &str) -> RpcResponse {
    let req: RpcRequest = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => {
            return RpcResponse {
                jsonrpc: "2.0",
                id: Value::Null,
                result: None,
                error: Some(RpcError { code: -32700, message: format!("parse error: {e}") }),
            };
        }
    };
    let id = req.id.clone();
    match dispatch(&req.method, &req.params) {
        Ok(result) => RpcResponse { jsonrpc: "2.0", id, result: Some(result), error: None },
        Err((code, message)) => RpcResponse {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(RpcError { code, message }),
        },
    }
}

fn req_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, (i32, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, format!("missing string param '{key}'")))
}

pub fn dispatch_value(method: &str, params: &Value) -> Result<Value, (i32, String)> {
    dispatch(method, params)
}

fn dispatch(method: &str, params: &Value) -> Result<Value, (i32, String)> {
    match method {
        "doctor" => serde_json::to_value(run_doctor()).map_err(|e| (-32603, e.to_string())),
        "docs.ls" => {
            let items: Vec<Value> = docs::list()
                .into_iter()
                .map(|(id, title)| json!({ "id": id, "title": title }))
                .collect();
            Ok(json!({ "topics": items }))
        }
        "docs.find" => {
            let query = req_str(params, "query")?;
            let hits: Vec<Value> = docs::find(query)
                .into_iter()
                .map(|d| json!({ "id": d.id, "title": d.title }))
                .collect();
            Ok(json!({ "matches": hits }))
        }
        "docs.cat" => {
            let id = req_str(params, "id")?;
            let d = docs::cat(id).ok_or_else(|| (-32602, format!("unknown doc topic '{id}'")))?;
            Ok(json!({ "id": d.id, "title": d.title, "body": d.body }))
        }
        "docs.schema" => {
            let schema_str = docs::schema_json().map_err(|e| (-32603, e.to_string()))?;
            let val: Value = serde_json::from_str(&schema_str).map_err(|e| (-32603, e.to_string()))?;
            Ok(val)
        }
        "asset.init" => {
            let bay = req_str(params, "bay")?;
            let out = req_str(params, "out")?;
            let mut ir = sample_ir_for_bay(bay);
            if let Some(p) = params.get("preset").and_then(Value::as_str).and_then(WearPreset::from_name) {
                apply_wear_preset(&mut ir, p);
            }
            if params.get("auto_rig").and_then(Value::as_bool).unwrap_or(true) {
                auto_rig_hard_surface(&mut ir);
            }
            let text = serde_json::to_string_pretty(&ir).map_err(|e| (-32603, e.to_string()))?;
            let out_path = PathBuf::from(out);
            if let Some(parent) = out_path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            std::fs::write(&out_path, text).map_err(|e| (-32603, e.to_string()))?;
            Ok(json!({ "ok": true, "path": out_path.display().to_string(), "parts": ir.parts.len() }))
        }
        "asset.build" => {
            let ir_path = PathBuf::from(req_str(params, "ir")?);
            let out_path = PathBuf::from(req_str(params, "out")?);
            let text = std::fs::read_to_string(&ir_path).map_err(|e| (-32602, format!("read ir: {e}")))?;
            let ir: AssetIr = serde_json::from_str(&text).map_err(|e| (-32602, format!("parse ir: {e}")))?;
            let bytes = export_ir_file(&ir, &out_path).map_err(|e| (-32603, e))?;
            Ok(json!({ "ok": true, "bytes": bytes, "path": out_path.display().to_string() }))
        }
        "asset.export_sample" => {
            let bay = req_str(params, "bay")?;
            let out = PathBuf::from(req_str(params, "out")?);
            let preset = params
                .get("preset")
                .and_then(Value::as_str)
                .and_then(WearPreset::from_name);
            let mut ir = sample_ir_for_bay(bay);
            if let Some(p) = preset {
                apply_wear_preset(&mut ir, p);
            }
            auto_rig_hard_surface(&mut ir);
            let bytes = export_ir_file(&ir, &out).map_err(|e| (-32603, e))?;
            Ok(json!({ "ok": true, "bay": ir.meta.id, "bytes": bytes, "path": out.display().to_string() }))
        }
        "asset.inspect" => {
            let input = PathBuf::from(req_str(params, "input")?);
            let rep = inspect_glb(&input).map_err(|e| (-32603, e))?;
            serde_json::to_value(rep).map_err(|e| (-32603, e.to_string()))
        }
        "asset.repair" => {
            let mesh = PathBuf::from(req_str(params, "mesh")?);
            let out = PathBuf::from(req_str(params, "out")?);
            let weld_tol = params.get("weld_tol").and_then(Value::as_f64).unwrap_or(0.00015) as f32;
            let ground_y0 = params.get("ground_y0").and_then(Value::as_bool).unwrap_or(true);
            let cfg = RepairConfig { weld_tol, ground_y0, ..Default::default() };
            let rep = repair_glb(&mesh, &out, &cfg).map_err(|e| (-32603, e))?;
            serde_json::to_value(rep).map_err(|e| (-32603, e.to_string()))
        }
        "mat.apply_preset" => {
            let ir_path = PathBuf::from(req_str(params, "ir")?);
            let preset_name = req_str(params, "preset")?;
            let preset = WearPreset::from_name(preset_name)
                .ok_or_else(|| (-32602, format!("unknown preset '{preset_name}'")))?;
            let text = std::fs::read_to_string(&ir_path).map_err(|e| (-32602, e.to_string()))?;
            let mut ir: AssetIr = serde_json::from_str(&text).map_err(|e| (-32602, e.to_string()))?;
            apply_wear_preset(&mut ir, preset);
            let out_text = serde_json::to_string_pretty(&ir).map_err(|e| (-32603, e.to_string()))?;
            std::fs::write(&ir_path, out_text).map_err(|e| (-32603, e.to_string()))?;
            if let Some(out_glb) = params.get("out_glb").and_then(Value::as_str) {
                export_ir_file(&ir, &PathBuf::from(out_glb)).map_err(|e| (-32603, e))?;
            }
            Ok(json!({ "ok": true, "preset": preset.label() }))
        }
        "rig.hard_surface" => {
            let ir_path = PathBuf::from(req_str(params, "ir")?);
            let text = std::fs::read_to_string(&ir_path).map_err(|e| (-32602, e.to_string()))?;
            let mut ir: AssetIr = serde_json::from_str(&text).map_err(|e| (-32602, e.to_string()))?;
            let rig = auto_rig_hard_surface(&mut ir);
            let out_text = serde_json::to_string_pretty(&ir).map_err(|e| (-32603, e.to_string()))?;
            std::fs::write(&ir_path, out_text).map_err(|e| (-32603, e.to_string()))?;
            Ok(json!({ "ok": true, "bones": rig.bones.len(), "rig": rig }))
        }
        "phys.set_tissue" => {
            let ir_path = PathBuf::from(req_str(params, "ir")?);
            let name = req_str(params, "name")?.to_string();
            let target_part = req_str(params, "target_part")?.to_string();
            let enabled = params.get("enabled").and_then(Value::as_bool).unwrap_or(false);
            let mode = match params.get("mode").and_then(Value::as_str).unwrap_or("rigid") {
                "chain" => SoftTissueMode::Chain,
                "jiggle_bone" => SoftTissueMode::JiggleBone,
                "soft_volume" => SoftTissueMode::SoftVolume,
                _ => SoftTissueMode::Rigid,
            };
            let text = std::fs::read_to_string(&ir_path).map_err(|e| (-32602, e.to_string()))?;
            let mut ir: AssetIr = serde_json::from_str(&text).map_err(|e| (-32602, e.to_string()))?;
            let zone = SoftTissueZone {
                name,
                enabled,
                mode,
                target_part,
                stiffness: params.get("stiffness").and_then(Value::as_f64).unwrap_or(0.75) as f32,
                damping: params.get("damping").and_then(Value::as_f64).unwrap_or(0.25) as f32,
                mass_kg: params.get("mass_kg").and_then(Value::as_f64).unwrap_or(1.0) as f32,
                ..SoftTissueZone::default()
            };
            ir.soft_tissue.retain(|z| z.name != zone.name);
            ir.soft_tissue.push(zone);
            let out_text = serde_json::to_string_pretty(&ir).map_err(|e| (-32603, e.to_string()))?;
            std::fs::write(&ir_path, out_text).map_err(|e| (-32603, e.to_string()))?;
            Ok(json!({ "ok": true, "zones": ir.soft_tissue.len() }))
        }
        "mat.bake_graph" => {
            let stem = params.get("stem").and_then(Value::as_str).unwrap_or("lapd_door");
            let preset_name = params.get("preset").and_then(Value::as_str).unwrap_or("patrol_worn");
            let preset = WearPreset::from_name(preset_name)
                .ok_or_else(|| (-32602, format!("unknown preset '{preset_name}'")))?;
            let decal = params.get("decal").and_then(Value::as_bool).unwrap_or(true);
            let size = params.get("size").and_then(Value::as_u64).unwrap_or(512) as u32;
            let out_dir = PathBuf::from(req_str(params, "out_dir")?);
            let res = bake_material_graph(
                stem,
                [0.90, 0.91, 0.92, 1.0],
                [0.06, 0.12, 0.26, 1.0],
                preset,
                decal,
                size,
                &out_dir,
            )
            .map_err(|e| (-32603, e))?;
            serde_json::to_value(res).map_err(|e| (-32603, e.to_string()))
        }
        "asset.export_chr" => {
            let bay_or_ir = req_str(params, "source")?;
            let out_path = PathBuf::from(req_str(params, "out")?);
            let ir = if bay_or_ir.ends_with(".json") && PathBuf::from(bay_or_ir).is_file() {
                let text = std::fs::read_to_string(bay_or_ir).map_err(|e| (-32602, e.to_string()))?;
                serde_json::from_str::<AssetIr>(&text).map_err(|e| (-32602, e.to_string()))?
            } else {
                sample_ir_for_bay(bay_or_ir)
            };
            let exported = export_chr_json(&ir, &out_path).map_err(|e| (-32603, e))?;
            serde_json::to_value(exported).map_err(|e| (-32603, e.to_string()))
        }
        "anim.from_dsl" => {
            let bay_or_ir = req_str(params, "source")?;
            let clip_name = req_str(params, "clip")?;
            let out_path = PathBuf::from(req_str(params, "out")?);
            let ir = if bay_or_ir.ends_with(".json") && PathBuf::from(bay_or_ir).is_file() {
                let text = std::fs::read_to_string(bay_or_ir).map_err(|e| (-32602, e.to_string()))?;
                serde_json::from_str::<AssetIr>(&text).map_err(|e| (-32602, e.to_string()))?
            } else {
                let mut ir = sample_ir_for_bay(bay_or_ir);
                auto_rig_hard_surface(&mut ir);
                ir
            };
            let clip_data = generate_dsl_clip(&ir, clip_name).map_err(|e| (-32602, e))?;
            let bytes = export_ir_with_clips_file(&ir, &[clip_data.clone()], &out_path).map_err(|e| (-32603, e))?;
            Ok(json!({
                "ok": true,
                "asset": ir.meta.id,
                "clip": clip_data.name,
                "tracks": clip_data.tracks.len(),
                "bytes": bytes,
                "path": out_path.display().to_string(),
            }))
        }
        "colab.recipe" => {
            let bay = params.get("bay").and_then(Value::as_str).unwrap_or("lapd_cruiser");
            let quality = params.get("quality").and_then(Value::as_str).unwrap_or("l4");
            let (gpu, backend, min_vram_gb) = if quality.eq_ignore_ascii_case("t4") {
                ("T4", "triposg", 16)
            } else {
                ("L4", "trellis2", 24)
            };
            Ok(json!({
                "bay": bay,
                "recommended_colab_gpu": gpu,
                "min_vram_gb": min_vram_gb,
                "neural_backend": backend,
                "runner_script": "crates/wiel_studio/sidecar/colab_neural_runner.py",
                "remote_command": format!(
                    "python /content/colab_neural_runner.py --bay {bay} --image /content/{bay}_ref.png --out /content/{bay}.glb --backend {backend}"
                ),
                "local_target": format!("assets/studio/{bay}.glb"),
                "post_validate": format!("wiel_studio validate-and-render assets/studio/{bay}.glb --mode all"),
                "cost_rule": "Terminate the Colab GPU runtime immediately after downloading the .glb to preserve Colab Pro Compute Units."
            }))
        }
        "sidecar.capabilities" => call_sidecar("capabilities", json!({})).map_err(|e| (-32603, e)),
        "gen.multiview" | "gen.image_to_3d" | "part.segment" | "part.complete_amodal" | "tex.delight" => {
            call_sidecar(method, params.clone()).map_err(|e| (-32603, e))
        }
        "validate_and_render" => {
            let input = PathBuf::from(req_str(params, "input")?);
            let mode_str = params.get("mode").and_then(Value::as_str).unwrap_or("shaded");
            if mode_str.eq_ignore_ascii_case("all") {
                let out_dir = PathBuf::from(req_str(params, "out_dir")?);
                let (report, paths) = validate_and_render_all(&input, &out_dir).map_err(|e| (-32603, e))?;
                let files: Vec<Value> = paths
                    .into_iter()
                    .map(|(m, p)| json!({ "mode": m, "path": p.display().to_string() }))
                    .collect();
                Ok(json!({ "report": report, "sheets": files }))
            } else {
                let mode = RenderMode::from_name(mode_str)
                    .ok_or_else(|| (-32602, format!("unknown render mode '{mode_str}'")))?;
                let out_png = PathBuf::from(req_str(params, "out_png")?);
                let report = validate_and_render_mode(&input, &out_png, mode).map_err(|e| (-32603, e))?;
                serde_json::to_value(report).map_err(|e| (-32603, e.to_string()))
            }
        }
        other => {
            let _ = export_sample_glb;
            Err((-32601, format!("method not found: '{other}'")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rpc_handles_docs_and_asset_roundtrip() {
        let r = handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"docs.ls"}"#);
        assert!(r.error.is_none());
        assert!(r.result.unwrap()["topics"].as_array().unwrap().len() >= 5);

        let dir = std::env::temp_dir().join(format!("wiel_rpc_test_{}", std::process::id()));
        let ir_path = dir.join("cruiser.ir.json");
        let glb_path = dir.join("cruiser.glb");

        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "asset.init",
            "params": { "bay": "lapd_cruiser", "out": ir_path.display().to_string(), "preset": "patrol_worn" }
        })
        .to_string();
        assert!(handle_line(&init_req).error.is_none());

        let build_req = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "asset.build",
            "params": { "ir": ir_path.display().to_string(), "out": glb_path.display().to_string() }
        })
        .to_string();
        let built = handle_line(&build_req);
        assert!(built.error.is_none(), "{built:?}");

        let inspect_req = json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "asset.inspect",
            "params": { "input": glb_path.display().to_string() }
        })
        .to_string();
        let insp = handle_line(&inspect_req);
        assert!(insp.error.is_none(), "{insp:?}");
        assert!(insp.result.unwrap()["grounded_y0"].as_bool().unwrap());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
