//! Count the trigger action types the campaign maps use, as the map
//! loader reads them (game/scripts/frame2.js:11283–11286): for each
//! `trigger` element, the attributes `actions_<n>_type` for `n` from 1 to
//! 100 that exist and are not the text `-1`, through `parseInt`.
//!
//! Run with `cargo run -p pb2_game --example campaign_actions`; it prints
//! a Markdown table, the most used type first, then by type, with the
//! maps that use each type and how often. The output depends only on
//! `maps/campaign/`.
use pb2_game::map_xml::unpack::{PACKED_PREFIX, unpack};
use pb2_game::map_xml::{XmlValue, read_xml};
use pb2_game::script_text::parse_int;
use std::collections::BTreeMap;
use std::path::Path;

/// `$lcMА0Т`: the actions a trigger can hold (frame2.js:11281).
const TRIGGER_ACTIONS: u32 = 100;

/// Campaign levels `c0a` to `c41a`.
const LEVELS: u32 = 42;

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

fn main() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../maps/campaign");
    let mut counts = Counts::new();
    for level in 0..LEVELS {
        let name = format!("c{level}a");
        let text = std::fs::read_to_string(root.join(format!("{name}.map")))
            .map_err(|error| format!("{name}: {error}"))?;
        count_map(&name, &text, &mut counts)?;
    }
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
    println!("| Type | Uses | Maps |");
    println!("|---:|---:|---|");
    for (total, kind, maps) in rows {
        let listed: Vec<String> = maps
            .iter()
            .map(|(map, count)| format!("{map} {count}"))
            .collect();
        println!("| {kind} | {total} | {} |", listed.join(", "));
    }
    Ok(())
}
