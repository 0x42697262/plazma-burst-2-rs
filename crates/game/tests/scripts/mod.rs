//! The path of a game script by its stable name, from the build's
//! `mapping/<build>/scripts.json`, so that a harness that reads a script of
//! the pinned game names no file of it.
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// The pinned build, whose mapping names the scripts.
const BUILD_FILE: &str = "tools/oracle/build.json";

/// The path of the script the build's mapping gives `name`, such as `sounds`.
///
/// # Errors
///
/// The build file or the mapping cannot be read, or it has no such script.
pub(crate) fn script_path(name: &str) -> Result<PathBuf, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: PathBuf| -> Result<Value, String> {
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        serde_json::from_str(&text).map_err(|error| error.to_string())
    };
    let build = read(root.join(BUILD_FILE))?;
    let build = build
        .get("build")
        .and_then(Value::as_str)
        .ok_or("the build file names no build")?;
    let scripts = read(root.join("mapping").join(build).join("scripts.json"))?;
    let folder = scripts
        .get("root")
        .and_then(Value::as_str)
        .ok_or("the mapping names no scripts folder")?;
    let script = scripts
        .get("scripts")
        .and_then(|scripts| scripts.get(name))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("the mapping names no script {name}"))?;
    Ok(root.join(folder).join(script))
}
