//! Launches the standalone `wiel_studio` binary in the background with `--export-dir <path>`.
//! Zero Cargo coupling: `wiel_rts` discovers `wiel_studio.exe` at runtime.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
const BIN_NAME: &str = "wiel_studio.exe";
#[cfg(not(windows))]
const BIN_NAME: &str = "wiel_studio";

/// Resolves the `wiel_studio` executable in priority order:
/// 1. `WIEL_STUDIO_BIN` environment variable
/// 2. Sibling binary next to the current `wiel_rts` executable
/// 3. `target/{iter,release,debug}/wiel_studio[.exe]` relative to cwd
/// 4. `PATH` lookup
pub fn find_binary() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("WIEL_STUDIO_BIN") {
        let p = PathBuf::from(env_path);
        if p.is_file() {
            return Some(p);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join(BIN_NAME);
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }

    for profile in ["iter", "release", "debug"] {
        let candidate = PathBuf::from("target").join(profile).join(BIN_NAME);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(BIN_NAME);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

/// Spawns `wiel_studio --export-dir <export_dir>` detached in the background.
pub fn spawn(export_dir: &Path) -> Result<PathBuf, &'static str> {
    let bin = find_binary().ok_or("3D STUDIO NOT FOUND - BUILD WITH: CARGO BUILD --PROFILE ITER -P WIEL_STUDIO")?;
    let _ = std::fs::create_dir_all(export_dir);
    let abs_export = std::fs::canonicalize(export_dir).unwrap_or_else(|_| export_dir.to_path_buf());
    Command::new(&bin)
        .arg("--export-dir")
        .arg(&abs_export)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "FAILED TO LAUNCH 3D STUDIO PROCESS")?;
    Ok(bin)
}
