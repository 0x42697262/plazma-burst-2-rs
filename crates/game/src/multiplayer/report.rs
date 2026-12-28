//! The explosion damage report `network_report`: what the local player's
//! explosions (and the April ray) did to each character since the last
//! report, keyed by the character as an object's property, which the
//! state sent every packet reports to the server once the server
//! answered the last one.
use crate::last_shot_by_gun::LastShotByGun;
use crate::number_text::number_to_string;
use alloc::string::String;
use alloc::vec::Vec;

/// What a report holds of one atom of a character: the pushes of the
/// atom (`tox`, `toy`) and the speed of its blood (`particles_tox`,
/// `particles_toy`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AtomReport {
    /// `tox`.
    pub tox: f64,
    /// `toy`.
    pub toy: f64,
    /// `particles_tox`.
    pub particles_tox: f64,
    /// `particles_toy`.
    pub particles_toy: f64,
}

/// What a report holds of one character.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportEntry {
    /// The property key of the character.
    pub key: String,
    /// `explosion_x`: `None` while the entry has no such property.
    pub explosion_x: Option<f64>,
    /// `explosion_y`: `None` while the entry has no such property.
    pub explosion_y: Option<f64>,
    /// `tox`: the character's pushes.
    pub tox: f64,
    /// `toy`.
    pub toy: f64,
    /// `stability_damage`.
    pub stability_damage: f64,
    /// `hea_damage`.
    pub hea_damage: f64,
    /// `hp_head_damage`.
    pub hp_head_damage: f64,
    /// `hp_arms_damage`.
    pub hp_arms_damage: f64,
    /// `hp_legs_damage`.
    pub hp_legs_damage: f64,
    /// `hp_body_damage`.
    pub hp_body_damage: f64,
    /// `thisis`, what made the damage: `None` while the entry has no
    /// such property.
    pub thisis: Option<LastShotByGun>,
    /// `respawns`: the character's respawns when the entry was made.
    pub respawns: f64,
    /// `affected_atoms`, by the atom's number on the character as a
    /// property key, in the order they were added.
    pub affected_atoms: Vec<(String, AtomReport)>,
}

/// The entry of character `key` (a number written as a property key),
/// made as the game makes it (zero pushes and damage, the character's
/// `respawns`, no atoms) when the report has none.
pub fn entry_for(
    report: &mut Vec<ReportEntry>,
    key: f64,
    respawns: f64,
) -> Option<&mut ReportEntry> {
    let key = number_to_string(key);
    if !report.iter().any(|entry| entry.key == key) {
        report.push(ReportEntry {
            key: key.clone(),
            explosion_x: None,
            explosion_y: None,
            tox: 0.0,
            toy: 0.0,
            stability_damage: 0.0,
            hea_damage: 0.0,
            hp_head_damage: 0.0,
            hp_arms_damage: 0.0,
            hp_legs_damage: 0.0,
            hp_body_damage: 0.0,
            thisis: None,
            respawns,
            affected_atoms: Vec::new(),
        });
    }
    report.iter_mut().find(|entry| entry.key == key)
}

/// The entry of character `key` the report has, `None` for none.
pub fn existing_entry(report: &mut [ReportEntry], key: f64) -> Option<&mut ReportEntry> {
    let key = number_to_string(key);
    report.iter_mut().find(|entry| entry.key == key)
}

/// The atom entry of atom `local` (its number on the character, written
/// as a property key), made with zeros when the entry has none.
pub fn atom_for(entry: &mut ReportEntry, local: f64) -> Option<&mut AtomReport> {
    let key = number_to_string(local);
    if !entry.affected_atoms.iter().any(|(found, _)| *found == key) {
        entry
            .affected_atoms
            .push((key.clone(), AtomReport::default()));
    }
    entry
        .affected_atoms
        .iter_mut()
        .find(|(found, _)| *found == key)
        .map(|(_, atom)| atom)
}

/// The largest array index plus one, past which a key is not an index.
const INDEX_LIMIT: f64 = 4_294_967_295.0;

/// The array index a property key names, `None` for a key that is
/// none.
#[expect(clippy::float_cmp, reason = "A whole number is its own floor")]
fn array_index(key: &str) -> Option<f64> {
    let number = crate::script_value::string_to_number(key);
    let is_index = (0.0..INDEX_LIMIT).contains(&number)
        && pb2_js_number::js_floor(number) == number
        && number_to_string(number) == key;
    if is_index {
        Some(number)
    } else {
        None
    }
}

/// The keys of an object in the order `for in` and `Object.keys` give
/// them: the array indices ascending, then the other keys in the order
/// they were added.
#[must_use]
pub fn key_order<'key>(keys: impl Iterator<Item = &'key str>) -> Vec<usize> {
    let mut indices: Vec<(f64, usize)> = Vec::new();
    let mut others: Vec<usize> = Vec::new();
    for (position, key) in keys.enumerate() {
        match array_index(key) {
            Some(number) => indices.push((number, position)),
            None => others.push(position),
        }
    }
    indices.sort_by(|first, second| {
        first
            .0
            .partial_cmp(&second.0)
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    let mut order: Vec<usize> = indices.into_iter().map(|(_, position)| position).collect();
    order.extend(others);
    order
}
