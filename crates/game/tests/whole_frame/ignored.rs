//! A projectile's list of targets it passes through, `$Аp0ре0`
//! (frame2.js:31455, filled by `$сOо01Т` at 31521–31528 and emptied by
//! `$AМ1clр` at 31458–31520): entries `{$T1c1lT: kind, $0AАеeA: index,
//! $HсIclM: target, time}`. The whole scope records the kind and the
//! index since the input-script captures (tools/oracle/physics-scope.ts);
//! `time` reads as `tim` (names/map.jsonl). An entry recorded without its
//! kind (older captures) is not loaded.

use crate::whole_frame::values::{ReplayResult, hex, number};
use pb2_game::atom::{IgnoredTarget, Projectile};
use serde_json::{Map, Value};

/// The list's property on a projectile.
const IGNORED: &str = "$Аp0ре0";

/// An entry's kind and index properties, and its time's name.
const KIND: &str = "$T1c1lT";
const INDEX: &str = "$0AАеeA";
const TIME: &str = "tim";

/// The kind texts (frame2.js `$Hоlрр`, `$cМНp1`, `$AАТрТ`, `$TAHо`).
const KINDS: [&str; 4] = ["player", "bullet", "gun", "barrel"];

/// Load the ignored targets of every recorded projectile whose entries
/// carry their kind.
pub(crate) fn load_ignored(puls: &mut [Option<Projectile>], recorded: &Value) -> ReplayResult<()> {
    let Some(slots) = recorded.as_array() else {
        return Ok(());
    };
    for (bullet, slot) in puls.iter_mut().zip(slots) {
        let (Some(bullet), Some(entries)) = (bullet, slot.get(IGNORED).and_then(Value::as_array))
        else {
            continue;
        };
        let mut loaded = Vec::new();
        for entry in entries {
            let Some(kind) = entry.get(KIND).and_then(Value::as_str) else {
                return Ok(());
            };
            let kind = KINDS
                .iter()
                .find(|known| **known == kind)
                .ok_or_else(|| format!("unknown ignored kind {kind}"))?;
            loaded.push(IgnoredTarget {
                kind,
                index: number(entry.get(INDEX).ok_or("ignored index")?)?,
                time: number(entry.get(TIME).ok_or("ignored time")?)?,
            });
        }
        bullet.ignored = loaded;
    }
    Ok(())
}

/// Write the ignored targets of every projectile into `dumped` (the
/// projectiles after the frame), each entry over the expected entry at its
/// place for the properties not modeled.
pub(crate) fn dump_ignored(puls: &[Option<Projectile>], dumped: &mut Value, after: &Value) {
    let Some(slots) = dumped.as_array_mut() else {
        return;
    };
    for (position, (bullet, slot)) in puls.iter().zip(slots.iter_mut()).enumerate() {
        let Some(bullet) = bullet else {
            continue;
        };
        let Some(fields) = slot.as_object_mut() else {
            continue;
        };
        if !fields.get(IGNORED).is_some_and(Value::is_array) {
            continue;
        }
        let wanted = after
            .get(position)
            .and_then(|found| found.get(IGNORED))
            .and_then(Value::as_array);
        let entries = bullet
            .ignored
            .iter()
            .enumerate()
            .map(|(place, target)| {
                let mut entry = wanted
                    .and_then(|list| list.get(place))
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_else(Map::new);
                entry.insert(TIME.to_owned(), hex(target.time));
                if entry.contains_key(KIND) {
                    entry.insert(KIND.to_owned(), Value::String(target.kind.to_owned()));
                    entry.insert(INDEX.to_owned(), hex(target.index));
                }
                Value::Object(entry)
            })
            .collect();
        fields.insert(IGNORED.to_owned(), Value::Array(entries));
    }
}
