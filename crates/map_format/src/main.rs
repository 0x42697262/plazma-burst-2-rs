//! Campaign tag inventory and optional dispatch-zero comparison.
use pb2_map_format::decode;
use std::{collections::BTreeMap, env, fs, path::PathBuf};

fn main() -> Result<(), String> {
    const LEVELS: usize = 42;
    let observations = env::args_os().nth(1).map(PathBuf::from);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../maps/campaign");
    println!("# Campaign inventory\n");
    println!("Each row counts the original tags of a campaign level.\n");
    println!("| Level | ID | Elements |\n|---:|---|---|");
    for index in 0..LEVELS {
        let name = format!("c{index}a");
        let packed = fs::read_to_string(root.join(format!("{name}.map")))
            .map_err(|error| error.to_string())?;
        let elements = decode(&packed).map_err(|error| format!("{name} {error:?}"))?;
        if let Some(directory) = &observations {
            let bytes = fs::read(directory.join(format!("{name}.json")))
                .map_err(|error| format!("{name} {error}"))?;
            let observed: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
            let tags = elements
                .iter()
                .map(|element| element.kind.name())
                .collect::<Vec<_>>();
            if observed.get("name").and_then(serde_json::Value::as_str) != Some(&name)
                || observed.get("counter").and_then(serde_json::Value::as_u64) != Some(0)
                || observed.get("kinds") != Some(&serde_json::json!(tags))
            {
                return Err(format!("{name} element sequence differs from browser"));
            }
        }
        let mut counts = BTreeMap::new();
        for element in &elements {
            let count = counts.entry(&element.kind).or_insert(0_usize);
            *count = count.saturating_add(1);
        }
        let listed = counts
            .into_iter()
            .map(|(kind, count)| format!("{} × {count}", kind.name()))
            .collect::<Vec<_>>();
        println!(
            "| {} | {name} | {} |",
            index.saturating_add(1),
            listed.join(", ")
        );
    }
    Ok(())
}
