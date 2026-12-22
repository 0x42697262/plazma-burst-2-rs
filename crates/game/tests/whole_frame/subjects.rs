//! The globals `mc` and `mc2` of the whole frame: each holds one element
//! of `mens`, `guns`, `barrels` or `vehicles`, which the sample records
//! as a copy of that element. The element is found by its recorded
//! copy before the frame; after it, the global is the dump of the element
//! [`State::mc`], [`State::mc_gun`], [`State::mc_vehicle`] or
//! [`State::mc2`] names. `globalThis.mc` is the same object.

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

/// Load the global `mc`; `false` when it names no element.
pub(crate) fn load_mc(state: &mut State, input: &Map<String, Value>, value: &Value) -> bool {
    state.mc = None;
    state.mc_gun = None;
    state.mc_vehicle = None;
    match find_subject(input, value) {
        Some(Subject::Character(position)) => state.mc = Some(position),
        Some(Subject::Gun(position)) => state.mc_gun = Some(position),
        Some(Subject::Vehicle(position)) => state.mc_vehicle = Some(position),
        Some(Subject::Barrel(_)) | None => return false,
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
    let mc = match (state.mc, state.mc_gun, state.mc_vehicle) {
        (Some(position), _, _) => Some(Subject::Character(position)),
        (None, Some(position), _) => Some(Subject::Gun(position)),
        (None, None, Some(position)) => Some(Subject::Vehicle(position)),
        (None, None, None) => None,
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
}
