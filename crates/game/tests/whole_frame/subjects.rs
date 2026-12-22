//! The globals `mc` and `mc2` of the whole frame: each holds one element
//! of `mens`, `guns`, `barrels` or `vehicles`, which the sample records
//! as a copy of that element. The element is found by its recorded
//! copy before the frame; after it, the global is the dump of the element
//! [`State::mc`], [`State::mc_gun`], [`State::mc_vehicle`],
//! [`State::mc_barrel`] or [`State::mc2`] names. `globalThis.mc` is the
//! same object. The entries of `temp_keep_dmg_belows` and
//! `temp_ignore_gun_pick` hold a character or a gun in `mc` the same way.

use pb2_game::contact::{State, Subject};
use serde_json::{Map, Value};

/// The lists a subject can be an element of, with the recorded name of
/// each.
const LISTS: [&str; 4] = ["mens", "guns", "barrels", "vehicles"];

/// The element of `input` whose recorded copy is `value`.
fn find_subject(input: &Map<String, Value>, value: &Value) -> Option<Subject> {
    LISTS.into_iter().find_map(|list| {
        let position = input
            .get(list)?
            .as_array()?
            .iter()
            .position(|element| element == value)?;
        Some(match list {
            "mens" => Subject::Character(position),
            "guns" => Subject::Gun(position),
            "barrels" => Subject::Barrel(position),
            _ => Subject::Vehicle(position),
        })
    })
}

/// The position in the list `list` of `input` of the element whose
/// recorded copy is `value`.
pub(crate) fn position_in(input: &Map<String, Value>, list: &str, value: &Value) -> Option<usize> {
    input
        .get(list)?
        .as_array()?
        .iter()
        .position(|element| element == value)
}

/// Load the global `mc`; `false` when it names no element.
pub(crate) fn load_mc(state: &mut State, input: &Map<String, Value>, value: &Value) -> bool {
    state.mc = None;
    state.mc_gun = None;
    state.mc_vehicle = None;
    state.mc_barrel = None;
    state.mc_flare = None;
    match find_subject(input, value) {
        Some(Subject::Character(position)) => state.mc = Some(position),
        Some(Subject::Gun(position)) => state.mc_gun = Some(position),
        Some(Subject::Vehicle(position)) => state.mc_vehicle = Some(position),
        Some(Subject::Barrel(position)) => state.mc_barrel = Some(position),
        None => return false,
    }
    true
}

/// Load the global `mc2`; `false` when it names no element.
pub(crate) fn load_mc2(state: &mut State, input: &Map<String, Value>, value: &Value) -> bool {
    state.mc2 = find_subject(input, value);
    state.mc2.is_some()
}

/// The dumped element `subject` names in `actual`.
fn element_of(actual: &Map<String, Value>, subject: Subject) -> Option<Value> {
    let (list, position) = match subject {
        Subject::Character(position) => ("mens", position),
        Subject::Gun(position) => ("guns", position),
        Subject::Barrel(position) => ("barrels", position),
        Subject::Vehicle(position) => ("vehicles", position),
    };
    actual.get(list)?.as_array()?.get(position).cloned()
}

/// Write `mc`, `mc2` and `globalThis.mc` of `actual` as the elements the
/// state names after the frame.
pub(crate) fn apply_subjects(state: &State, actual: &mut Value) {
    let Some(fields) = actual.as_object_mut() else {
        return;
    };
    let mc = match (state.mc, state.mc_gun, state.mc_vehicle, state.mc_barrel) {
        (Some(position), _, _, _) => Some(Subject::Character(position)),
        (None, Some(position), _, _) => Some(Subject::Gun(position)),
        (None, None, Some(position), _) => Some(Subject::Vehicle(position)),
        (None, None, None, Some(position)) => Some(Subject::Barrel(position)),
        (None, None, None, None) => None,
    };
    if let Some(element) = mc.and_then(|subject| element_of(fields, subject)) {
        if fields.contains_key("mc") {
            fields.insert("mc".to_owned(), element.clone());
        }
        let global = fields
            .get_mut("globalThis")
            .and_then(Value::as_object_mut)
            .filter(|global| global.contains_key("mc"));
        if let Some(global) = global {
            global.insert("mc".to_owned(), element);
        }
    }
    let mc2 = state
        .mc2
        .and_then(|subject| element_of(fields, subject))
        .filter(|_| fields.contains_key("mc2"));
    if let Some(element) = mc2 {
        fields.insert("mc2".to_owned(), element);
    }
    let kept = state
        .temp_keep_dmg_belows
        .iter()
        .map(|entry| pb2_game::atom::slot(entry.character).map(Subject::Character))
        .collect::<Vec<_>>();
    let ignored = state
        .temp_ignore_gun_pick
        .iter()
        .map(|entry| Some(Subject::Gun(entry.gun)))
        .collect::<Vec<_>>();
    for (list, subjects) in [
        ("temp_keep_dmg_belows", kept),
        ("temp_ignore_gun_pick", ignored),
    ] {
        let elements = subjects
            .into_iter()
            .map(|subject| subject.and_then(|found| element_of(fields, found)))
            .collect::<Vec<_>>();
        let Some(entries) = fields.get_mut(list).and_then(Value::as_array_mut) else {
            continue;
        };
        for (entry, element) in entries.iter_mut().zip(elements) {
            if let (Some(entry), Some(element)) = (entry.as_object_mut(), element) {
                entry.insert("mc".to_owned(), element);
            }
        }
    }
}
