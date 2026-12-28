//! Writes the parts of `pb2_game` that come from the mapping of the pinned
//! game build (`tools/oracle/build.json`, `mapping/<build>/`) into
//! `OUT_DIR`, where the crate includes them: the identifiers of the build
//! whose text is behavior and the texts of its functions a map can read
//! (`original_names.rs`) and the places of the
//! original the translation names (`sites.rs`). The output depends only on
//! those files, so it is the same on every machine.
mod json;
mod names;
mod sites;
mod texts;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// The pinned build, relative to the repository root.
const BUILD_FILE: &str = "tools/oracle/build.json";

/// The mapping of every build, under the repository root.
const MAPPING_ROOT: &str = "mapping";

/// Read a JSON file and tell Cargo to run again when it changes.
fn read(path: &Path) -> Result<json::Json, String> {
    println!("cargo::rerun-if-changed={}", path.display());
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    json::parse(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn main() -> Result<(), String> {
    let manifest = env::var("CARGO_MANIFEST_DIR").map_err(|error| error.to_string())?;
    let root = Path::new(&manifest).join("../..");
    let build = read(&root.join(BUILD_FILE))?;
    let build = build
        .get("build")
        .and_then(json::Json::as_text)
        .ok_or("the build file names no build")?;
    let mapping = root.join(MAPPING_ROOT).join(build);
    let output = PathBuf::from(env::var("OUT_DIR").map_err(|error| error.to_string())?);
    let mut names = names::source(&read(&mapping.join("names.json"))?)?;
    names.push_str(&texts::source(&read(&mapping.join("texts.json"))?)?);
    fs::write(output.join("original_names.rs"), names).map_err(|error| error.to_string())?;
    let sites = sites::source(
        &read(&mapping.join("sites.json"))?,
        &read(&mapping.join("scripts.json"))?,
    )?;
    fs::write(output.join("sites.rs"), sites).map_err(|error| error.to_string())?;
    Ok(())
}
