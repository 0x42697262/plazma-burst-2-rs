//! Count the trigger action types maps use, as the map loader reads them
//! (game/scripts/frame2.js:11283–11286): for each `trigger` element, the
//! attributes `actions_<n>_type` for `n` from 1 to 100 that exist and are
//! not the text `-1`, through `parseInt`.
//!
//! `cargo run -p pb2_game --example campaign_actions` prints a Markdown
//! table of the campaign levels `maps/campaign/c0a.map` to `c41a.map`, the
//! most used type first, then by type, with the maps that use each type
//! and how often. The output depends only on `maps/campaign/`.
//!
//! `cargo run -p pb2_game --example campaign_actions -- <folder>…` counts
//! every `.map` and `.xml` file of each folder instead and prints, per
//! type, only the uses, the number of maps using it and whether
//! `pb2_game::trigger` translates its case: no map name, so the table can
//! be kept where the maps themselves may not be.
use pb2_game::map_xml::unpack::{PACKED_PREFIX, unpack};
use pb2_game::map_xml::{XmlValue, read_xml};
use pb2_game::script_text::parse_int;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `$lcMА0Т`: the actions a trigger can hold (frame2.js:11281).
const TRIGGER_ACTIONS: u32 = 100;

/// Campaign levels `c0a` to `c41a`.
const LEVELS: u32 = 42;

/// The highest case label of the runner's `switch` (actions.js:6389).
const LAST_CASE: u32 = 559;

/// The file extensions of a map: packed campaign text or map XML.
const MAP_EXTENSIONS: [&str; 2] = ["map", "xml"];

/// Action type to map name to count.
type Counts = BTreeMap<String, BTreeMap<String, u32>>;

fn count_map(name: &str, text: &str, counts: &mut Counts) -> Result<(), String> {
    let text = if text.starts_with(PACKED_PREFIX) {
        unpack(text)
    } else {
        text.to_owned()
    };
    let elements = read_xml(&format!("<r>{text}</r>")).map_err(|error| format!("{error:?}"))?;
    for element in &elements {
        if element.name().map_err(|error| format!("{error:?}"))? != "trigger" {
            continue;
        }
        let attributes = element.attributes().map_err(|error| format!("{error:?}"))?;
        for action in 1..=TRIGGER_ACTIONS {
            let key = format!("actions_{action}_type");
            let Some((_, XmlValue::Text(kind))) =
                attributes.iter().find(|(found, _)| *found == key)
            else {
                continue;
            };
            if kind == "-1" {
                continue;
            }
            let kind = pb2_game::number_text::number_to_string(parse_int(kind));
            *counts
                .entry(kind)
                .or_default()
                .entry(name.to_owned())
                .or_default() += 1;
        }
    }
    Ok(())
}

/// The rows of `counts`, the most used type first, then by type.
fn ranked(counts: &Counts) -> Vec<(u32, &String, &BTreeMap<String, u32>)> {
    let mut rows: Vec<(u32, &String, &BTreeMap<String, u32>)> = counts
        .iter()
        .map(|(kind, maps)| (maps.values().sum(), kind, maps))
        .collect();
    rows.sort_by(|left, right| {
        right.0.cmp(&left.0).then_with(|| {
            let left_kind = left.1.parse::<i64>().unwrap_or(i64::MAX);
            let right_kind = right.1.parse::<i64>().unwrap_or(i64::MAX);
            left_kind.cmp(&right_kind)
        })
    });
    rows
}

fn count_campaign() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../maps/campaign");
    let mut counts = Counts::new();
    for level in 0..LEVELS {
        let name = format!("c{level}a");
        let text = std::fs::read_to_string(root.join(format!("{name}.map")))
            .map_err(|error| format!("{name}: {error}"))?;
        count_map(&name, &text, &mut counts)?;
    }
    println!("| Type | Uses | Maps |");
    println!("|---:|---:|---|");
    for (total, kind, maps) in ranked(&counts) {
        let listed: Vec<String> = maps
            .iter()
            .map(|(map, count)| format!("{map} {count}"))
            .collect();
        println!("| {kind} | {total} | {} |", listed.join(", "));
    }
    Ok(())
}

/// The map files of `folder`, by path.
fn map_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        std::fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|error| format!("{}: {error}", folder.display()))?
            .path();
        let is_map = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| MAP_EXTENSIONS.contains(&extension));
        if is_map {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Whether `kind` is a case label `pb2_game::trigger` translates.
fn translation_of(kind: &str) -> &'static str {
    let is_translated = kind
        .parse::<u32>()
        .is_ok_and(pb2_game::trigger::is_case_translated);
    if is_translated {
        "yes"
    } else {
        "no"
    }
}

fn count_folders(folders: &[String]) -> Result<(), String> {
    let mut counts = Counts::new();
    let mut maps_total = 0_u32;
    for folder in folders {
        for path in map_files(Path::new(folder))? {
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let name = path.display().to_string();
            count_map(&name, &text, &mut counts)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            maps_total += 1;
        }
    }
    let rows = ranked(&counts);
    let uses_total: u32 = rows.iter().map(|(total, _, _)| total).sum();
    let translated: Vec<&(u32, &String, &BTreeMap<String, u32>)> = rows
        .iter()
        .filter(|(_, kind, _)| translation_of(kind) == "yes")
        .collect();
    let uses_translated: u32 = translated.iter().map(|(total, _, _)| total).sum();
    let with_case: Vec<&(u32, &String, &BTreeMap<String, u32>)> = rows
        .iter()
        .filter(|(_, kind, _)| {
            kind.parse::<u32>()
                .ok()
                .and_then(pb2_game::trigger::case_first_line)
                .is_some()
        })
        .collect();
    let uses_with_case: u32 = with_case.iter().map(|(total, _, _)| total).sum();
    let labels_total = (0..=LAST_CASE)
        .filter(|label| pb2_game::trigger::case_first_line(*label).is_some())
        .count();
    let labels_translated = (0..=LAST_CASE)
        .filter(|label| pb2_game::trigger::is_case_translated(*label))
        .count();
    println!(
        "{maps_total} maps, {} action types, {uses_total} uses; {} types with a case of the {labels_total} labels, {uses_with_case} uses; translated: {} types, {uses_translated} uses ({labels_translated} labels in all)",
        rows.len(),
        with_case.len(),
        translated.len()
    );
    println!();
    println!("| Type | Uses | Maps | Translated |");
    println!("|---:|---:|---:|---|");
    for (total, kind, maps) in rows {
        println!(
            "| {kind} | {total} | {} | {} |",
            maps.len(),
            translation_of(kind)
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let folders: Vec<String> = std::env::args().skip(1).collect();
    if folders.is_empty() {
        count_campaign()
    } else {
        count_folders(&folders)
    }
}
