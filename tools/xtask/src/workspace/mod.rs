//! Check workspace declarations without downloading dependency sources.
use crate::lint;
use serde_json::Value;
use std::{
    collections::{BTreeSet, HashSet},
    error::Error,
    fs,
    path::Path,
    process::Command,
};

/// The pinned game build, whose mapping `mapping/<build>/` the tuning check reads.
const BUILD_FILE: &str = "tools/oracle/build.json";

fn allowed(source: &str, target: &str, internal: bool) -> bool {
    match source {
        "pb2_js_number" => target == "libm",
        "pb2_game" => target == "pb2_js_number",
        "pb2_map_format" => !internal,
        "pb2_preview" => !internal || target == "pb2_asset_import",
        "pb2_asset_import" => matches!(target, "png" | "serde_json"),
        "pb2_desktop" => !internal || target == "pb2_game",
        "pb2_asset_import_cli" | "xtask" => true,
        _ => false,
    }
}

/// The constants of a Rust file that its mapping cites from the game's
/// lines: the items of `mapping/<build>/rust/<file>.json` with a citation of a
/// `game/` file that names lines, by their name.
fn mapped_constants(workspace: &Path, file: &Path) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let build: Value = serde_json::from_str(&fs::read_to_string(workspace.join(BUILD_FILE))?)?;
    let build = build
        .get("build")
        .and_then(Value::as_str)
        .ok_or("Missing build")?;
    let relative = file.strip_prefix(workspace)?.with_extension("json");
    let mapping = workspace
        .join("mapping")
        .join(build)
        .join("rust")
        .join(relative);
    let mut cited = BTreeSet::new();
    if !mapping.exists() {
        return Ok(cited);
    }
    let module: Value = serde_json::from_str(&fs::read_to_string(mapping)?)?;
    for item in module
        .get("items")
        .and_then(Value::as_array)
        .ok_or("Missing items")?
    {
        let from_game = item["original"].as_array().is_some_and(|citations| {
            citations.iter().any(|citation| {
                citation["file"]
                    .as_str()
                    .is_some_and(|path| path.starts_with("game/"))
                    && citation["lines"]
                        .as_str()
                        .is_some_and(|lines| !lines.is_empty())
            })
        });
        let name = item["item"].as_str().ok_or("Missing item")?;
        let leaf = name.rsplit("::").next().unwrap_or(name);
        if from_game {
            cited.insert(leaf.split('#').next().unwrap_or(leaf).to_owned());
        }
    }
    Ok(cited)
}

fn inspect(workspace: &Path, root: &Path, errors: &mut Vec<String>) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(root)? {
        let item = entry?;
        let path = item.path();
        let kind = item.file_type()?;
        if kind.is_dir() && item.file_name() != "target" {
            inspect(workspace, &path, errors)?;
        } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
            let source = fs::read_to_string(&path)?;
            let tuning = if item.file_name() == "tuning.rs" {
                Some(mapped_constants(workspace, &path)?)
            } else {
                None
            };
            let issues = lint::check(&source, tuning.as_ref())
                .map_err(|error| format!("{}: {error}", path.display()))?;
            for reason in issues {
                errors.push(format!("{}:{reason}", path.display()));
            }
        }
    }
    Ok(())
}

fn name(item: &Value) -> Result<&str, Box<dyn Error>> {
    Ok(item["name"].as_str().ok_or("Missing metadata name")?)
}

pub(crate) fn check() -> Result<(), Box<dyn Error>> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--locked", "--format-version=1", "--no-deps"])
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)?;
    let workspace = Path::new(
        metadata
            .get("workspace_root")
            .and_then(Value::as_str)
            .ok_or("Missing workspace root")?,
    );
    let packages = metadata
        .get("packages")
        .and_then(Value::as_array)
        .ok_or("Missing packages")?;
    let members = packages
        .iter()
        .map(name)
        .collect::<Result<HashSet<_>, _>>()?;
    let mut errors = Vec::new();
    for package in packages {
        let source = name(package)?;
        let manifest = Path::new(
            package["manifest_path"]
                .as_str()
                .ok_or("Missing manifest")?,
        );
        inspect(
            workspace,
            manifest.parent().ok_or("Missing crate root")?,
            &mut errors,
        )?;
        for dependency in package["dependencies"]
            .as_array()
            .ok_or("Missing dependencies")?
        {
            let target = name(dependency)?;
            let internal = members.contains(target);
            if !internal && dependency["kind"] == "dev" {
                continue;
            }
            if !allowed(source, target, internal) {
                errors.push(format!("{source} cannot depend on {target}"));
            }
        }
    }
    errors.sort();
    if !errors.is_empty() {
        return Err(errors.join("\n").into());
    }
    println!("Checked {} workspace packages", packages.len());
    Ok(())
}

#[cfg(test)]
mod dependencies;
