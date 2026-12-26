//! The globals `mc` and `mc2` of the whole frame: each holds one element
//! of `mens`, `guns`, `barrels` or `vehicles`, which the sample records
//! as a copy of that element. The element is found by its recorded
//! copy before the frame; after it, the global is the dump of the element
//! [`State::mc`] or [`State::mc2`] names. `globalThis.mc` and `root.mc`
//! are the same object. The entries of `temp_keep_dmg_belows` and
//! `temp_ignore_gun_pick` hold a character or a gun in `mc` the same way.

use pb2_game::contact::{CameraLock, State, Subject, ThirdClip};
use pb2_game::map_load::level::ClipRef;
use serde_json::{Map, Value};

/// The lists a subject can be an element of, with the recorded name of
/// each.
const LISTS: [&str; 4] = ["mens", "guns", "barrels", "vehicles"];

/// The lens flares' list, `flare`, whose loop leaves `mc` at its last
/// flare.
const FLARES: &str = "flare";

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
    state.mc = match find_subject(input, value) {
        Some(Subject::Character(position)) => ClipRef::Character(position),
        Some(Subject::Gun(position)) => ClipRef::Gun(position),
        Some(Subject::Vehicle(position)) => ClipRef::Vehicle(position),
        Some(Subject::Barrel(position)) => ClipRef::Barrel(position),
        Some(Subject::Decor(position)) => ClipRef::Decor(position),
        None => match position_in(input, FLARES, value) {
            Some(position) => ClipRef::Flare(position),
            None => return false,
        },
    };
    true
}

/// Load the global `mc2`; `false` when it names no element.
pub(crate) fn load_mc2(state: &mut State, input: &Map<String, Value>, value: &Value) -> bool {
    state.mc2 = find_subject(input, value);
    state.mc2.is_some()
}

/// Load the global `mcc`; `false` when it names no element.
pub(crate) fn load_mcc(state: &mut State, input: &Map<String, Value>, value: &Value) -> bool {
    state.mcc = find_subject(input, value);
    state.mcc.is_some()
}

/// Load the global `mc3`: `undefined`, `null`, an element, or a clip no
/// list holds (the new `player` clip of cases 514 and 515).
pub(crate) fn load_mc3(state: &mut State, input: &Map<String, Value>, value: &Value) {
    state.mc3 = match value {
        Value::Null => ThirdClip::Null,
        found if crate::whole_frame::values::is_undefined(found) => ThirdClip::Undefined,
        _ => find_subject(input, value).map_or(ThirdClip::NewCharacterClip, ThirdClip::Subject),
    };
}

/// Write `mc3` of `actual` as [`State::mc3`] names it after the call; a
/// clip no list holds, whose properties the state does not keep, as the
/// sample recorded it.
pub(crate) fn apply_mc3(state: &State, actual: &mut Value, wanted: &Value) {
    let Some(fields) = actual.as_object_mut() else {
        return;
    };
    if !fields.contains_key("mc3") {
        return;
    }
    let value = match state.mc3 {
        ThirdClip::Undefined => Some(serde_json::json!(["undefined"])),
        ThirdClip::Null => Some(Value::Null),
        ThirdClip::Subject(subject) => element_of(fields, subject),
        ThirdClip::NewCharacterClip => wanted.get("mc3").cloned(),
    };
    if let Some(value) = value {
        fields.insert("mc3".to_owned(), value);
    }
}

/// The dumped element `subject` names in `actual`.
fn element_of(actual: &Map<String, Value>, subject: Subject) -> Option<Value> {
    let (list, position) = match subject {
        Subject::Character(position) => ("mens", position),
        Subject::Gun(position) => ("guns", position),
        Subject::Barrel(position) => ("barrels", position),
        Subject::Vehicle(position) => ("vehicles", position),
        Subject::Decor(position) => ("decors", position),
    };
    actual.get(list)?.as_array()?.get(position).cloned()
}

/// Write `mc`, `mc2` and `globalThis.mc` of `actual` as the elements the
/// state names after the frame.
pub(crate) fn apply_subjects(state: &State, actual: &mut Value) {
    let Some(fields) = actual.as_object_mut() else {
        return;
    };
    let mc = match state.mc {
        ClipRef::Character(position) => element_of(fields, Subject::Character(position)),
        ClipRef::Gun(position) => element_of(fields, Subject::Gun(position)),
        ClipRef::Vehicle(position) => element_of(fields, Subject::Vehicle(position)),
        ClipRef::Barrel(position) => element_of(fields, Subject::Barrel(position)),
        ClipRef::Flare(position) => fields
            .get(FLARES)
            .and_then(Value::as_array)
            .and_then(|flares| flares.get(position))
            .cloned(),
        ClipRef::Undefined
        | ClipRef::Null
        | ClipRef::Door(_)
        | ClipRef::Switch(_)
        | ClipRef::BackgroundSprite(_)
        | ClipRef::Region(_)
        | ClipRef::WaterClip(_)
        | ClipRef::Decor(_)
        | ClipRef::FormerGun
        | ClipRef::UnlistedGun => None,
    };
    if let Some(element) = mc {
        if fields.contains_key("mc") {
            fields.insert("mc".to_owned(), element.clone());
        }
        for holder in ["globalThis", "root"] {
            let global = fields
                .get_mut(holder)
                .and_then(Value::as_object_mut)
                .filter(|global| global.contains_key("mc"));
            if let Some(global) = global {
                global.insert("mc".to_owned(), element.clone());
            }
        }
    }
    let mc2 = state
        .mc2
        .and_then(|subject| element_of(fields, subject))
        .filter(|_| fields.contains_key("mc2"));
    if let Some(element) = mc2 {
        fields.insert("mc2".to_owned(), element);
    }
    let mcc = state
        .mcc
        .and_then(|subject| element_of(fields, subject))
        .filter(|_| fields.contains_key("mcc"));
    if let Some(element) = mcc {
        fields.insert("mcc".to_owned(), element);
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

/// The global `mc` after the frame where it holds a gun a trigger replaced
/// ([`ClipRef::FormerGun`]): the old gun as [`State::former_gun`] holds
/// it, over its record before the frame, off the display (`isRemoved`).
pub(crate) fn apply_former_gun(
    state: &mut State,
    input: &Map<String, Value>,
    wanted: &Value,
    actual: &mut Value,
) {
    if state.mc != ClipRef::FormerGun {
        return;
    }
    let Some(gun) = state.former_gun.as_deref_mut() else {
        return;
    };
    let global_mc = |fields: &Map<String, Value>| {
        fields.get("mc").cloned().or_else(|| {
            fields
                .get("globalThis")
                .and_then(|global| global.get("mc"))
                .cloned()
        })
    };
    let before = global_mc(input);
    let Some(after) = wanted.as_object().and_then(global_mc) else {
        return;
    };
    let mut element = crate::whole_frame::objects::dump_gun(gun, before.as_ref(), &after);
    if let Some(fields) = element
        .as_object_mut()
        .filter(|fields| fields.contains_key("isRemoved"))
    {
        fields.insert("isRemoved".to_owned(), Value::Bool(true));
    }
    let Some(fields) = actual.as_object_mut() else {
        return;
    };
    if fields.contains_key("mc") {
        fields.insert("mc".to_owned(), element.clone());
    }
    for holder in ["globalThis", "root"] {
        let global = fields
            .get_mut(holder)
            .and_then(Value::as_object_mut)
            .filter(|global| global.contains_key("mc"));
        if let Some(global) = global {
            global.insert("mc".to_owned(), element.clone());
        }
    }
}

/// The global `lock_camera_region`, which holds a region by reference.
pub(crate) const LOCK_CAMERA_REGION: &str = "lock_camera_region";

/// Load `lock_camera_region`: `null`, `undefined`, or the element of
/// `regions` it equals.
pub(crate) fn load_camera_lock(
    state: &mut State,
    input: &Map<String, Value>,
    value: &Value,
) -> crate::whole_frame::values::ReplayResult<()> {
    let is_undefined = crate::whole_frame::values::is_undefined(value);
    state.lock_camera_region = match (value.is_null(), is_undefined) {
        (true, _) => CameraLock::Null,
        (false, true) => CameraLock::Undefined,
        (false, false) => {
            let position = position_in(input, "regions", value)
                .ok_or("lock_camera_region is no element of regions")?;
            CameraLock::Region(position)
        }
    };
    Ok(())
}

/// Write `lock_camera_region` of `actual`: the element of `regions` it
/// names as that list reads back after the frame.
pub(crate) fn dump_camera_lock(state: &State, actual: &mut Map<String, Value>) {
    if !actual.contains_key(LOCK_CAMERA_REGION) {
        return;
    }
    let value = match state.lock_camera_region {
        CameraLock::Null => Value::Null,
        CameraLock::Undefined => serde_json::json!(["undefined"]),
        CameraLock::Region(position) => actual
            .get("regions")
            .and_then(Value::as_array)
            .and_then(|regions| regions.get(position))
            .cloned()
            .unwrap_or(Value::Null),
    };
    actual.insert(LOCK_CAMERA_REGION.to_owned(), value);
}
