use crate::lint;
use crate::workspace::original_lines;
use serde_json::Value;
use std::{error::Error, fs, path::Path};

/// The repository root, two folders above this package.
fn workspace() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The line `mapping/<build>/sites.json` gives the site `name`.
fn site_line(name: &str) -> Result<u64, Box<dyn Error>> {
    let mapping = workspace()
        .join("mapping")
        .join(crate::workspace::build(workspace())?);
    let sites: Value = serde_json::from_str(&fs::read_to_string(mapping.join("sites.json"))?)?;
    Ok(sites
        .get("sites")
        .and_then(|sites| sites.get(name))
        .and_then(|site| site.get("line"))
        .and_then(Value::as_u64)
        .ok_or("Missing site")?)
}

/// The pinned build's mapping refuses a real site's line put back in place
/// of its `Site`, and passes a real file whose case labels and limits are
/// numbers the mapping also cites as lines.
#[test]
fn the_pinned_mapping_refuses_a_site_line_and_keeps_game_values() -> Result<(), Box<dyn Error>> {
    let roots = [
        workspace().join("crates"),
        workspace().join("apps"),
        workspace().join("tools"),
    ];
    let roots: Vec<&Path> = roots.iter().map(std::path::PathBuf::as_path).collect();
    let original = original_lines(workspace(), &roots)?;
    let site = "ThirdPass1";
    let reader = fs::read_to_string(workspace().join("crates/game/src/map_load/third_pass.rs"))?;
    assert!(lint::check(&reader, None, &original)?.is_empty());
    let named = format!("Site::{site}");
    assert!(reader.contains(&named));
    let line = site_line(site)?.to_string();
    let numbered = reader.replacen(&named, &line, 1);
    assert_eq!(lint::check(&numbered, None, &original)?.len(), 1);
    let runner = fs::read_to_string(workspace().join("crates/game/src/trigger/mod.rs"))?;
    let mut cited = 0_usize;
    for word in runner.split(|character: char| !character.is_ascii_digit()) {
        if word
            .parse::<u32>()
            .is_ok_and(|number| original.lines.contains(&number))
        {
            cited += 1;
        }
    }
    assert!(cited > 0);
    assert!(lint::check(&runner, None, &original)?.is_empty());
    Ok(())
}
