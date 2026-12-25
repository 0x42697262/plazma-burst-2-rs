//! Capture values by readable names. The oracle samples the original's
//! globals and properties under their obfuscated identifiers; a replay reads
//! them through the readable name table of the game build,
//! `mapping/<build>/names.json`, so the harnesses name nothing of the
//! obfuscated build. [`readable`] renames every object key the table knows,
//! at any depth, to [`ORIGINAL_SIGIL`] and its name (`@holding_vehicle`),
//! which no key the oracle reads by its own name has; a key the table does
//! not know (`x`, `mc`, a level variable) stays.
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The pinned build, whose mapping holds the names.
const BUILD_FILE: &str = "tools/oracle/build.json";

/// The mapping of every build, under the repository root.
const MAPPING_ROOT: &str = "mapping";

/// The readable name table of a build's mapping.
const NAMES_FILE: &str = "names.json";

/// The mark of a key that was an identifier of the original.
const ORIGINAL_SIGIL: char = '@';

/// The repository root, two levels above this crate.
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The readable name of each obfuscated identifier of the pinned build.
///
/// # Errors
///
/// The build file or the names table cannot be read or parsed.
fn load() -> Result<BTreeMap<String, String>, String> {
    let root = repository();
    let build: Value = serde_json::from_str(
        &fs::read_to_string(root.join(BUILD_FILE)).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let build = build
        .get("build")
        .and_then(Value::as_str)
        .ok_or("the build file names no build")?;
    let path = root.join(MAPPING_ROOT).join(build).join(NAMES_FILE);
    let table: Value = serde_json::from_str(
        &fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?,
    )
    .map_err(|error| error.to_string())?;
    let names = table
        .get("names")
        .and_then(Value::as_object)
        .ok_or("the names table has no names")?;
    names
        .iter()
        .map(|(obfuscated, entry)| {
            let name = entry
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("{obfuscated} has no name"))?;
            Ok((obfuscated.clone(), name.to_owned()))
        })
        .collect()
}

/// The table, read once per test binary.
fn table() -> Result<&'static BTreeMap<String, String>, String> {
    static TABLE: OnceLock<Result<BTreeMap<String, String>, String>> = OnceLock::new();
    TABLE.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// The readable name of `key`, or `key` itself where the table has none.
///
/// # Errors
///
/// The table cannot be read.
pub(crate) fn name_of(key: &str) -> Result<String, String> {
    Ok(table()?.get(key).cloned().unwrap_or_else(|| key.to_owned()))
}

/// The key [`readable`] gives `key`: [`ORIGINAL_SIGIL`] and its readable
/// name, or `key` itself where the table has none.
///
/// # Errors
///
/// The table cannot be read.
pub(crate) fn key_of(key: &str) -> Result<String, String> {
    let name = name_of(key)?;
    if name == key {
        return Ok(name);
    }
    Ok(format!("{ORIGINAL_SIGIL}{name}"))
}

/// `value` with every object key the table knows renamed, at any depth.
///
/// # Errors
///
/// The table cannot be read, or two keys of one object read alike.
pub(crate) fn readable(value: Value) -> Result<Value, String> {
    rename(value, &key_of)
}

/// [`readable`] with a given lookup of a key's name.
///
/// # Errors
///
/// The lookup fails, or two keys of one object read alike.
pub(crate) fn rename(
    value: Value,
    lookup: &dyn Fn(&str) -> Result<String, String>,
) -> Result<Value, String> {
    match value {
        Value::Object(object) => {
            let mut renamed = Map::new();
            for (key, child) in object {
                let child = rename(child, lookup)?;
                let name = lookup(&key)?;
                if renamed.contains_key(&name) {
                    return Err(format!("two keys of one object read as {name}"));
                }
                renamed.insert(name, child);
            }
            Ok(Value::Object(renamed))
        }
        Value::Array(items) => items
            .into_iter()
            .map(|item| rename(item, lookup))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        other => Ok(other),
    }
}
