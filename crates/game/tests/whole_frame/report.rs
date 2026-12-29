//! The explosion damage report `network_report` as recorded: an object
//! keyed by the character, each entry an object of its pushes, damage,
//! respawns, its explosion's place and source where it has them, and its
//! atoms (`affected_atoms`, keyed by the atom's number on the character).

use crate::whole_frame::values::{ReplayResult, hex, is_number, number};
use pb2_game::last_shot_by_gun::LastShotByGun;
use pb2_game::multiplayer::report::{AtomReport, ReportEntry};
use serde_json::{Map, Value, json};

/// The recorded key of an entry's source, `thisis`.
const SOURCE: &str = "source";

/// A recorded object.
fn entries(value: &Value) -> ReplayResult<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| format!("network_report: expected an object, got {value}").into())
}

/// A recorded number field.
fn field_number(entry: &Map<String, Value>, key: &str) -> ReplayResult<f64> {
    number(
        entry
            .get(key)
            .ok_or_else(|| format!("network_report: no {key}"))?,
    )
}

/// A recorded number field an entry may not have.
fn optional_number(entry: &Map<String, Value>, key: &str) -> ReplayResult<Option<f64>> {
    entry.get(key).map(number).transpose()
}

/// The recorded report, its characters in the order `for in` gives them.
pub(crate) fn load(value: &Value) -> ReplayResult<Vec<ReportEntry>> {
    let recorded = entries(value)?;
    let keys: Vec<&String> = recorded.keys().collect();
    let order = pb2_game::multiplayer::report::key_order(keys.iter().map(|key| key.as_str()));
    let mut report = Vec::new();
    for position in order {
        let key = keys.get(position).ok_or("network_report: key")?;
        let entry = entries(recorded.get(key.as_str()).ok_or("network_report: entry")?)?;
        let thisis = match entry.get(SOURCE) {
            None => None,
            Some(found) if is_number(found) => Some(LastShotByGun::Number(number(found)?)),
            Some(Value::String(text)) => Some(LastShotByGun::Text(Box::leak(
                text.clone().into_boxed_str(),
            ))),
            Some(found) => return Err(format!("network_report: source {found}").into()),
        };
        let atoms = entries(entry.get("affected_atoms").ok_or("affected_atoms")?)?;
        let atom_keys: Vec<&String> = atoms.keys().collect();
        let mut affected_atoms = Vec::new();
        for at in pb2_game::multiplayer::report::key_order(atom_keys.iter().map(|key| key.as_str()))
        {
            let atom_key = atom_keys.get(at).ok_or("network_report: atom key")?;
            let atom = entries(atoms.get(atom_key.as_str()).ok_or("network_report: atom")?)?;
            affected_atoms.push((
                (*atom_key).clone(),
                AtomReport {
                    tox: field_number(atom, "tox")?,
                    toy: field_number(atom, "toy")?,
                    particles_tox: field_number(atom, "particles_tox")?,
                    particles_toy: field_number(atom, "particles_toy")?,
                },
            ));
        }
        report.push(ReportEntry {
            key: (*key).clone(),
            explosion_x: optional_number(entry, "explosion_x")?,
            explosion_y: optional_number(entry, "explosion_y")?,
            tox: field_number(entry, "tox")?,
            toy: field_number(entry, "toy")?,
            stability_damage: field_number(entry, "stability_damage")?,
            hea_damage: field_number(entry, "hea_damage")?,
            hp_head_damage: field_number(entry, "hp_head_damage")?,
            hp_arms_damage: field_number(entry, "hp_arms_damage")?,
            hp_legs_damage: field_number(entry, "hp_legs_damage")?,
            hp_body_damage: field_number(entry, "hp_body_damage")?,
            thisis,
            respawns: field_number(entry, "respawns")?,
            affected_atoms,
        });
    }
    Ok(report)
}

/// The report as recorded.
pub(crate) fn json(report: &[ReportEntry]) -> Value {
    let mut written = Map::new();
    for entry in report {
        let mut fields = Map::new();
        let atoms: Map<String, Value> = entry
            .affected_atoms
            .iter()
            .map(|(key, atom)| {
                (
                    key.clone(),
                    json!({
                        "tox": hex(atom.tox),
                        "toy": hex(atom.toy),
                        "particles_tox": hex(atom.particles_tox),
                        "particles_toy": hex(atom.particles_toy),
                    }),
                )
            })
            .collect();
        fields.insert("affected_atoms".to_owned(), Value::Object(atoms));
        for (key, value) in [
            ("explosion_x", entry.explosion_x),
            ("explosion_y", entry.explosion_y),
        ] {
            if let Some(found) = value {
                fields.insert(key.to_owned(), hex(found));
            }
        }
        for (key, value) in [
            ("tox", entry.tox),
            ("toy", entry.toy),
            ("stability_damage", entry.stability_damage),
            ("hea_damage", entry.hea_damage),
            ("hp_head_damage", entry.hp_head_damage),
            ("hp_arms_damage", entry.hp_arms_damage),
            ("hp_legs_damage", entry.hp_legs_damage),
            ("hp_body_damage", entry.hp_body_damage),
            ("respawns", entry.respawns),
        ] {
            fields.insert(key.to_owned(), hex(value));
        }
        match entry.thisis {
            Some(LastShotByGun::Number(found)) => {
                fields.insert(SOURCE.to_owned(), hex(found));
            }
            Some(LastShotByGun::Text(found)) => {
                fields.insert(SOURCE.to_owned(), json!(found));
            }
            None => {}
        }
        written.insert(entry.key.clone(), Value::Object(fields));
    }
    Value::Object(written)
}
