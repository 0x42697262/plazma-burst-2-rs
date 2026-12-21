//! Campaign tag inventory and optional dispatch-zero comparison.
use pb2_map_format::{Kind, decode};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

fn main() -> Result<(), String> {
    const LEVELS: usize = 42;
    let observations = env::args_os().nth(1).map(PathBuf::from);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../maps/campaign");
    println!("# Campaign inventory\n");
    println!(
        "Each row counts the original tags in file order. Partial support covers static box geometry and the local player spawn. Materials, equipment, other player attributes and all elements in the last column lack full simulation support.\n"
    );
    println!("| Level | ID | Partial | Unsupported |\n|---:|---|---|---|");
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
            if name == "c24a" {
                let geometry =
                    pb2_map_format::inspect(&elements).map_err(|error| format!("{error:?}"))?;
                let mut grid = observed.get("grid").ok_or("missing grid")?.clone();
                let origin = grid
                    .get_mut("origin")
                    .and_then(serde_json::Value::as_array_mut)
                    .ok_or("origin")?;
                for value in origin {
                    *value = serde_json::json!(value.as_f64().ok_or("coordinate")?);
                }
                if geometry.grid() != grid {
                    return Err("campaign grid differs".into());
                }
                let boxes: Vec<[f64; 5]> =
                    serde_json::from_value(observed.get("boxes").ok_or("boxes")?.clone())
                        .map_err(|error| error.to_string())?;
                let spawn: [f64; 4] =
                    serde_json::from_value(observed.get("spawn").ok_or("spawn")?.clone())
                        .map_err(|error| error.to_string())?;
                if !geometry
                    .walls()
                    .map(|wall| wall.map(f64::to_bits))
                    .eq(boxes.iter().map(|wall| wall.map(f64::to_bits)))
                    || geometry.spawn().map(f64::to_bits) != spawn.map(f64::to_bits)
                {
                    return Err("campaign walls or spawn differ".into());
                }
                eprintln!("c24a static grid, {} boxes and spawn matched", boxes.len());
            }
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
        let mut partial = Vec::new();
        let mut unsupported = Vec::new();
        for (kind, count) in counts {
            let label = format!("{} × {count}", kind.name());
            match kind {
                Kind::Wall | Kind::Player => partial.push(label),
                _ => unsupported.push(label),
            }
        }
        println!(
            "| {} | {name} | {} | {} |",
            index.saturating_add(1),
            partial.join(", "),
            unsupported.join(", ")
        );
    }
    Ok(())
}
