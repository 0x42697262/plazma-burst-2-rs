//! The readable name table the replays read captures through
//! (`tests/names/mod.rs`): each lookup the harnesses rely on. It reads the
//! repository's files, which a WASI run cannot.
#![cfg(not(target_family = "wasm"))]

mod names;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;

/// A lookup over two made-up identifiers, as the mapping names them.
fn table() -> impl Fn(&str) -> Result<String, String> {
    let names = BTreeMap::from([
        (
            String::from("$sample_vehicle"),
            String::from("holding_vehicle"),
        ),
        (String::from("$sample_riders"), String::from("riders")),
    ]);
    move |key| Ok(names.get(key).cloned().unwrap_or_else(|| key.to_owned()))
}

/// The identifiers the build's table gives `name`, read from the table
/// itself, so that this file names no identifier of the build.
fn identifiers_named(name: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let build: Value = serde_json::from_str(&std::fs::read_to_string(
        root.join("tools/oracle/build.json"),
    )?)?;
    let build = build
        .get("build")
        .and_then(Value::as_str)
        .ok_or("no build")?;
    let path = root.join("mapping").join(build).join("names.json");
    let table: Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let names = table
        .get("names")
        .and_then(Value::as_object)
        .ok_or("no names")?;
    Ok(names
        .iter()
        .filter(|(_, entry)| entry.get("name").and_then(Value::as_str) == Some(name))
        .map(|(identifier, _)| identifier.clone())
        .collect())
}

#[test]
fn a_known_key_takes_its_readable_name() -> Result<(), String> {
    let renamed = names::rename(json!({"$sample_vehicle": 1}), &table())?;
    assert_eq!(renamed, json!({"holding_vehicle": 1}));
    Ok(())
}

#[test]
fn a_plain_key_stays() -> Result<(), String> {
    let renamed = names::rename(json!({"x": 1, "mc": {"y": 2}}), &table())?;
    assert_eq!(renamed, json!({"x": 1, "mc": {"y": 2}}));
    Ok(())
}

#[test]
fn keys_are_renamed_at_any_depth_and_in_arrays() -> Result<(), String> {
    let sample = json!({"mens": [{"$sample_riders": [{"$sample_vehicle": 0}]}]});
    let renamed = names::rename(sample, &table())?;
    assert_eq!(
        renamed,
        json!({"mens": [{"riders": [{"holding_vehicle": 0}]}]})
    );
    Ok(())
}

#[test]
fn values_are_not_renamed() -> Result<(), String> {
    let renamed = names::rename(json!({"x": "$sample_vehicle"}), &table())?;
    assert_eq!(renamed, json!({"x": "$sample_vehicle"}));
    Ok(())
}

#[test]
fn two_keys_that_read_alike_are_refused() {
    let found = names::rename(
        json!({"$sample_vehicle": 1, "holding_vehicle": 2}),
        &table(),
    );
    assert!(found.is_err());
}

#[test]
fn the_build_table_names_the_harness_keys() -> Result<(), Box<dyn Error>> {
    for name in [
        "holding_vehicle",
        "riders",
        "ignored",
        "door_start_horizontal",
        "start_horizontal",
        "cmpg_money",
    ] {
        let found = identifiers_named(name)?;
        let identifier = found
            .first()
            .ok_or(format!("no identifier reads as {name}"))?;
        assert_eq!(names::name_of(identifier)?, name);
        let key = format!("@{name}");
        assert_eq!(names::key_of(identifier)?, key);
        let renamed = names::readable(json!({identifier.as_str(): 1}))?;
        assert_eq!(renamed, json!({key: 1}));
    }
    assert_eq!(names::name_of("x")?, "x");
    assert_eq!(names::key_of("x")?, "x");
    Ok(())
}

/// The build script writes the XML reader's tag key from the same table:
/// it is the one identifier the table names `tag_key`.
#[test]
fn the_generated_tag_key_is_the_tables_identifier() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        identifiers_named("tag_key")?,
        [pb2_game::original_names::TAG_KEY]
    );
    assert_eq!(
        pb2_game::map_xml::TAG_KEY,
        pb2_game::original_names::TAG_KEY
    );
    assert_eq!(names::name_of(pb2_game::map_xml::TAG_KEY)?, "tag_key");
    Ok(())
}
