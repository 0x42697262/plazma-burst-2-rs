//! Check workspace declarations without downloading dependency sources.
use crate::lint;
use crate::lint::original_lines::OriginalLines;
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
        "pb2_game" => matches!(target, "pb2_js_number" | "pb2_text"),
        "pb2_text" => matches!(
            target,
            "skrifa"
                | "read-fonts"
                | "num-traits"
                | "pb2_js_number"
                | "unicode-bidi"
                | "unicode-script"
                | "unicode-properties"
        ),
        "pb2_map_format" => !internal,
        "pb2_preview" => !internal || target == "pb2_asset_import",
        "pb2_asset_import" => matches!(target, "png" | "serde_json"),
        "pb2_desktop" => !internal || matches!(target, "pb2_game" | "pb2_text"),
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

/// The pinned build's name.
fn build(workspace: &Path) -> Result<String, Box<dyn Error>> {
    let build: Value = serde_json::from_str(&fs::read_to_string(workspace.join(BUILD_FILE))?)?;
    Ok(build
        .get("build")
        .and_then(Value::as_str)
        .ok_or("Missing build")?
        .to_owned())
}

/// The lines of a citation's line list: `10–12, 30 and 41`.
fn cited_lines(list: &str, into: &mut BTreeSet<u32>) {
    for range in list
        .split([',', ' '])
        .filter(|part| !part.is_empty() && *part != "and")
    {
        let mut ends = range.split(['–', '-']).map(str::parse::<u32>);
        let (Some(Ok(start)), end) = (ends.next(), ends.next()) else {
            continue;
        };
        let end = match end {
            Some(Ok(end)) => end,
            Some(Err(_)) | None => start,
        };
        into.extend(start..=end);
    }
}

/// Every line of the game's scripts the mapping cites, from the Rust
/// files' entries, and the lines of its sites and case labels.
fn mapped_lines(root: &Path, into: &mut BTreeSet<u32>) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(root)? {
        let item = entry?;
        let path = item.path();
        if item.file_type()?.is_dir() {
            mapped_lines(&path, into)?;
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let module: Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
        let items = module.get("items").and_then(Value::as_array);
        for item in items.into_iter().flatten() {
            let citations = item.get("original").and_then(Value::as_array);
            for citation in citations.into_iter().flatten() {
                let is_script = citation
                    .get("file")
                    .and_then(Value::as_str)
                    .is_some_and(|file| file.starts_with(concat!("game/", "scripts/")));
                if is_script {
                    let lines = citation.get("lines").and_then(Value::as_str);
                    cited_lines(lines.unwrap_or_default(), into);
                }
            }
        }
    }
    Ok(())
}

/// The lines of the original no literal may give as a line, and the line
/// parameters of the workspace's functions.
fn original_lines(workspace: &Path, roots: &[&Path]) -> Result<OriginalLines, Box<dyn Error>> {
    let mapping = workspace.join("mapping").join(build(workspace)?);
    let mut original = OriginalLines::default();
    mapped_lines(&mapping.join("rust"), &mut original.lines)?;
    let sites: Value = serde_json::from_str(&fs::read_to_string(mapping.join("sites.json"))?)?;
    let named = sites.get("sites").and_then(Value::as_object);
    for site in named.into_iter().flatten().map(|(_, site)| site) {
        if let Some(line) = site
            .get("line")
            .and_then(Value::as_u64)
            .and_then(|line| u32::try_from(line).ok())
        {
            original.lines.insert(line);
        }
    }
    let cases = sites.get("cases").and_then(Value::as_object);
    for line in cases.into_iter().flatten().map(|(_, line)| line) {
        if let Some(line) = line.as_u64().and_then(|line| u32::try_from(line).ok()) {
            original.lines.insert(line);
        }
    }
    for root in roots {
        parameters(root, &mut original)?;
    }
    Ok(original)
}

/// The line parameters of the functions of every Rust file under `root`.
fn parameters(root: &Path, original: &mut OriginalLines) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(root)? {
        let item = entry?;
        let path = item.path();
        let kind = item.file_type()?;
        if kind.is_dir() && item.file_name() != "target" {
            parameters(&path, original)?;
        } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
            let file = syn::parse_file(&fs::read_to_string(&path)?)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            lint::original_lines::collect_parameters(&file, &mut original.parameters);
        }
    }
    Ok(())
}

fn inspect(
    workspace: &Path,
    root: &Path,
    original: &OriginalLines,
    errors: &mut Vec<String>,
) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(root)? {
        let item = entry?;
        let path = item.path();
        let kind = item.file_type()?;
        if kind.is_dir() && item.file_name() != "target" {
            inspect(workspace, &path, original, errors)?;
        } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
            let source = fs::read_to_string(&path)?;
            let tuning = if item.file_name() == "tuning.rs" {
                Some(mapped_constants(workspace, &path)?)
            } else {
                None
            };
            let issues = lint::check(&source, tuning.as_ref(), original)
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
    let roots = packages
        .iter()
        .map(|package| {
            package["manifest_path"]
                .as_str()
                .and_then(|manifest| Path::new(manifest).parent())
                .ok_or("Missing crate root")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let original = original_lines(workspace, &roots)?;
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
            &original,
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
#[cfg(test)]
mod line_literals;
