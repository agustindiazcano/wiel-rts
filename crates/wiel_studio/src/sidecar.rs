//! Lazy JSON-RPC 2.0 client for the optional Python/CUDA neural sidecar (`studio_ai_worker.py`).
//!
//! Never required for core Rust studio builds or 0-VRAM workflows; spawns Python only when
//! explicitly queried (`sidecar-status` or neural generation RPC calls).

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

fn find_worker_script() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("crates/wiel_studio/sidecar/studio_ai_worker.py"),
        PathBuf::from("sidecar/studio_ai_worker.py"),
    ];
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside = dir.join("sidecar/studio_ai_worker.py");
            if beside.is_file() {
                return Some(beside);
            }
        }
    }
    None
}

/// Calls a single JSON-RPC 2.0 method on `studio_ai_worker.py` lazily.
pub fn call_sidecar(method: &str, params: Value) -> Result<Value, String> {
    let script = find_worker_script().ok_or("studio_ai_worker.py not found")?;
    let python = if Command::new("python").arg("--version").output().is_ok_and(|o| o.status.success()) {
        "python"
    } else {
        "python3"
    };

    let mut child = Command::new(python)
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn {python}: {e}"))?;

    let req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": method,
        "params": params,
    });
    if let Some(mut stdin) = child.stdin.take() {
        writeln!(stdin, "{req}").map_err(|e| format!("write sidecar stdin: {e}"))?;
    }

    let stdout = child.stdout.take().ok_or("sidecar stdout missing")?;
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| format!("read sidecar stdout: {e}"))?;
    let _ = child.wait();

    if line.trim().is_empty() {
        return Err("empty response from studio_ai_worker.py".into());
    }
    let val: Value = serde_json::from_str(line.trim()).map_err(|e| format!("parse sidecar JSON: {e}"))?;
    if let Some(err) = val.get("error") {
        return Err(format!("sidecar error: {err}"));
    }
    Ok(val.get("result").cloned().unwrap_or(Value::Null))
}
