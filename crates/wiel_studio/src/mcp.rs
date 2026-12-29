//! Native Model Context Protocol (MCP) stdio server (`wiel_studio mcp`).
//!
//! Exposes Wiel 3D Studio's atomic compiler, GPU baker, Motion DSL, `.chr` retargeter, and
//! headless `wgpu` validator directly to MCP-capable AI agents (`initialize`, `tools/list`,
//! `tools/call`) with zero external dependencies.

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

use crate::{map_tools, rpc};

pub fn run_mcp_stdio() -> Result<(), String> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin read: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_mcp_line(trimmed) {
            let out = serde_json::to_string(&resp).map_err(|e| format!("json encode: {e}"))?;
            writeln!(stdout, "{out}").map_err(|e| format!("stdout write: {e}"))?;
            stdout.flush().map_err(|e| format!("stdout flush: {e}"))?;
        }
    }
    Ok(())
}

pub fn handle_mcp_line(line: &str) -> Option<Value> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("parse error: {e}") }
            }));
        }
    };
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or(Value::Null);

    // Notifications (no id) do not receive responses
    let id = id?;

    let response = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "wiel-studio",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": tool_definitions() }
        }),
        "tools/call" => {
            let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            if let Some(answer) = map_tools::call(tool_name, &args) {
                let result = match answer {
                    Ok(content) => json!({ "content": content }),
                    Err(why) => json!({ "isError": true, "content": [{ "type": "text", "text": why }] }),
                };
                return Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
            }
            let rpc_method = match tool_name {
                "studio_doctor" => "doctor",
                "studio_docs_ls" => "docs.ls",
                "studio_docs_find" => "docs.find",
                "studio_docs_cat" => "docs.cat",
                "studio_export_sample" => "asset.export_sample",
                "studio_inspect" => "asset.inspect",
                "studio_repair" => "asset.repair",
                "studio_bake_material" => "mat.bake_graph",
                "studio_animate" => "anim.from_dsl",
                "studio_export_chr" => "asset.export_chr",
                "studio_validate_and_render" => "validate_and_render",
                "studio_colab_recipe" => "colab.recipe",
                "studio_sidecar_status" => "sidecar.capabilities",
                other => other,
            };
            match rpc::dispatch_value(rpc_method, &args) {
                Ok(val) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{
                            "type": "text",
                            "text": serde_json::to_string_pretty(&val).unwrap_or_default()
                        }]
                    }
                }),
                Err((_code, msg)) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "isError": true,
                        "content": [{ "type": "text", "text": msg }]
                    }
                }),
            }
        }
        other => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("unknown MCP method '{other}'") }
        }),
    };

    Some(response)
}

fn tool_definitions() -> Value {
    let mut all = json!([
        {
            "name": "studio_doctor",
            "description": "Check headless wgpu GPU adapter (DX12/Vulkan) and optional Python/CUDA sidecar availability.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "studio_docs_ls",
            "description": "List all offline Wiel 3D Studio documentation topics.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "studio_export_sample",
            "description": "Compile and export one of the 8 hero showcase bays to a binary .glb with optional wear preset.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "bay": { "type": "string" },
                    "out": { "type": "string" },
                    "preset": { "type": "string", "enum": ["factory_new", "patrol_worn", "battle_damaged"] }
                },
                "required": ["bay", "out"]
            }
        },
        {
            "name": "studio_inspect",
            "description": "Inspect a .glb file deterministically (nodes, materials, extensions, bounds, Y=0 grounding).",
            "inputSchema": {
                "type": "object",
                "properties": { "input": { "type": "string" } },
                "required": ["input"]
            }
        },
        {
            "name": "studio_repair",
            "description": "Clean and repair an external or neural .glb into a watertight manifold with consistent outward normals and Y=0 grounding (0 VRAM, pure Rust).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mesh": { "type": "string" },
                    "out": { "type": "string" },
                    "weld_tol": { "type": "number" },
                    "ground_y0": { "type": "boolean" }
                },
                "required": ["mesh", "out"]
            }
        },
        {
            "name": "studio_bake_material",
            "description": "Run the WGSL compute Layered PBR Material Graph baker (albedo.png, orm.png, normal.png) with optional OBB LAPD decal.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "stem": { "type": "string" },
                    "preset": { "type": "string" },
                    "decal": { "type": "boolean" },
                    "size": { "type": "integer" },
                    "out_dir": { "type": "string" }
                },
                "required": ["out_dir"]
            }
        },
        {
            "name": "studio_animate",
            "description": "Generate a Declarative Motion DSL clip and pack real glTF 2.0 animation channels into a .glb.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source": { "type": "string" },
                    "clip": { "type": "string" },
                    "out": { "type": "string" }
                },
                "required": ["source", "clip", "out"]
            }
        },
        {
            "name": "studio_export_chr",
            "description": "Retarget a humanoid asset to wiel-engine's canonical 13-bone .chr skeleton.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source": { "type": "string" },
                    "out": { "type": "string" }
                },
                "required": ["source", "out"]
            }
        },
        {
            "name": "studio_validate_and_render",
            "description": "Validate a .glb (manifold, outward normals, Y=0, scale) and render 6-view diagnostic turnaround PNG(s).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input": { "type": "string" },
                    "mode": { "type": "string", "enum": ["shaded", "wireframe", "normals", "silhouette", "uv", "all"] },
                    "out_png": { "type": "string" },
                    "out_dir": { "type": "string" }
                },
                "required": ["input"]
            }
        },
        {
            "name": "studio_colab_recipe",
            "description": "Get the exact Google Colab Pro remote GPU recipe (T4 16GB TripoSG or L4 24GB TRELLIS.2) to generate a photorealistic .glb via colab-cli-mcp and hot-reload into MODEL SHOWCASE.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "bay": { "type": "string" },
                    "quality": { "type": "string", "enum": ["t4", "l4"] }
                },
                "required": ["bay"]
            }
        }
    ]);
    if let Some(list) = all.as_array_mut() {
        list.extend(map_tools::definitions());
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_tools_list_respond_cleanly() {
        let init = handle_mcp_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#).unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "wiel-studio");

        let list = handle_mcp_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#).unwrap();
        assert!(list["result"]["tools"].as_array().unwrap().len() >= 8);

        let call = handle_mcp_line(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"studio_docs_ls","arguments":{}}}"#,
        )
        .unwrap();
        assert!(call["result"]["content"][0]["text"].as_str().unwrap().contains("overview"));
    }
}
