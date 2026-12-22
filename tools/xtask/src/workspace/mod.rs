//! Check workspace declarations without downloading dependency sources.
use crate::lint;
use serde_json::Value;
use std::{collections::HashSet, error::Error, fs, path::Path, process::Command};

fn allowed(source: &str, target: &str, internal: bool) -> bool {
    match source {
        "pb2_js_number" => target == "libm",
        "pb2_sim" | "pb2_game" => target == "pb2_js_number",
        "pb2_map_format" => !internal || matches!(target, "pb2_sim" | "pb2_js_number"),
        "pb2_preview" => !internal || matches!(target, "pb2_sim" | "pb2_asset_import"),
        "pb2_asset_import" => matches!(target, "png" | "serde_json"),
        "pb2_desktop" => {
            !internal
                || matches!(
                    target,
                    "pb2_sim" | "pb2_game" | "pb2_preview" | "pb2_map_format" | "pb2_asset_import"
                )
        }
        "pb2_asset_import_cli" | "xtask" => true,
        _ => false,
    }
}

fn inspect(root: &Path, errors: &mut Vec<String>) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(root)? {
        let item = entry?;
        let path = item.path();
        let kind = item.file_type()?;
        if kind.is_dir() && item.file_name() != "target" {
            inspect(&path, errors)?;
        } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
            let source = fs::read_to_string(&path)?;
            let tuning = item.file_name() == "tuning.rs";
            let issues = lint::check(&source, tuning)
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
        inspect(manifest.parent().ok_or("Missing crate root")?, &mut errors)?;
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
