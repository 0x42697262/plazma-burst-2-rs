//! The barrels of the whole frame: each barrel's numbers, the atoms and
//! constraints its break makes, and its part clips, the halves `b1` and
//! `b2` and the debris `g0` to `g9`, whose position, turn, opacity and
//! visibility the break and the barrel loop write. A clip's `visible` is
//! an accessor over `_visible`; the sampler records both.

use crate::whole_frame::objects::{dump_element, load_element};
use crate::whole_frame::values::{ReplayResult, Slot, flag, hex, is_undefined, number, object};
use pb2_game::atom::{Barrel, BarrelClip};
use pb2_game::barrel_slots::Slots;
use pb2_game::map_load::level::{BarrelRecord, MapText, StartBarrel};
use serde_json::{Map, Value, json};

/// The modeled properties of a barrel, by recorded name.
fn barrel_slot<'target>(barrel: &'target mut Barrel, key: &str) -> Option<Slot<'target>> {
    let [left2, right2, cross3, cross4, mid1, mid2] = &mut barrel.broken_chains;
    let [g0, g1, g2, g3, g4, g5, g6, g7, g8, g9] = &mut barrel.debris_atoms;
    Some(match key {
        "visible" | "_visible" => Slot::Flag(&mut barrel.visible),
        "master" => Slot::Number(&mut barrel.master),
        "rotation" => Slot::Number(&mut barrel.rotation),
        "ch_cross2" => Slot::Number(&mut barrel.ch_cross2),
        "b_left_top" => Slot::Number(&mut barrel.b_left_top),
        "b_left_bottom" => Slot::Number(&mut barrel.b_left_bottom),
        "b_right_bottom" => Slot::Number(&mut barrel.b_right_bottom),
        "b_right_top" => Slot::Number(&mut barrel.b_right_top),
        "b_left1" => Slot::Number(&mut barrel.b_left1),
        "b_right1" => Slot::Number(&mut barrel.b_right1),
        "b_left2" => Slot::Number(&mut barrel.b_left2),
        "b_right2" => Slot::Number(&mut barrel.b_right2),
        "ch_left" => Slot::Number(&mut barrel.ch_left),
        "ch_right" => Slot::Number(&mut barrel.ch_right),
        "ch_cross1" => Slot::Number(&mut barrel.ch_cross1),
        "ch_left2" => Slot::Number(left2),
        "ch_right2" => Slot::Number(right2),
        "ch_cross3" => Slot::Number(cross3),
        "ch_cross4" => Slot::Number(cross4),
        "ch_mid1" => Slot::Number(mid1),
        "ch_mid2" => Slot::Number(mid2),
        "b_g0" => Slot::MaybeNumber(g0),
        "b_g1" => Slot::MaybeNumber(g1),
        "b_g2" => Slot::MaybeNumber(g2),
        "b_g3" => Slot::MaybeNumber(g3),
        "b_g4" => Slot::MaybeNumber(g4),
        "b_g5" => Slot::MaybeNumber(g5),
        "b_g6" => Slot::MaybeNumber(g6),
        "b_g7" => Slot::MaybeNumber(g7),
        "b_g8" => Slot::MaybeNumber(g8),
        "b_g9" => Slot::MaybeNumber(g9),
        "dist" => Slot::Number(&mut barrel.dist),
        "hea" => Slot::Number(&mut barrel.hea),
        "mdl" => Slot::Text(&mut barrel.mdl),
        "position_horizontal" => Slot::Number(&mut barrel.position_horizontal),
        "position_vertical" => Slot::Number(&mut barrel.position_vertical),
        _ => return None,
    })
}

/// The part clips of a barrel with their recorded names.
fn parts(barrel: &mut Barrel) -> Vec<(String, &mut BarrelClip)> {
    let mut found = vec![
        ("b1".to_owned(), &mut barrel.b1),
        ("b2".to_owned(), &mut barrel.b2),
    ];
    for (piece, clip) in barrel.debris.iter_mut().enumerate() {
        found.push((format!("g{piece}"), clip));
    }
    found
}

/// A recorded part clip.
pub(crate) fn load_part(clip: &mut BarrelClip, recorded: &Value) -> ReplayResult<()> {
    clip.position_horizontal = number(crate::whole_frame::field(recorded, "position_horizontal")?)?;
    clip.position_vertical = number(crate::whole_frame::field(recorded, "position_vertical")?)?;
    clip.rotation = number(crate::whole_frame::field(recorded, "rotation")?)?;
    clip.alpha = number(crate::whole_frame::field(recorded, "alpha")?)?;
    clip.visible = flag(crate::whole_frame::field(recorded, "visible")?)?;
    Ok(())
}

/// A part clip after the frame over its recorded object.
pub(crate) fn dump_part(clip: &BarrelClip, recorded: &Map<String, Value>) -> Value {
    let mut fields = recorded.clone();
    fields.insert(
        "position_horizontal".to_owned(),
        hex(clip.position_horizontal),
    );
    fields.insert("position_vertical".to_owned(), hex(clip.position_vertical));
    fields.insert("rotation".to_owned(), hex(clip.rotation));
    fields.insert("alpha".to_owned(), hex(clip.alpha));
    for key in ["visible", "_visible"] {
        if fields.contains_key(key) {
            fields.insert(key.to_owned(), json!(clip.visible));
        }
    }
    Value::Object(fields)
}

/// The recorded barrels with their part clips, and the loader's part of
/// each (its `tox`, `toy`, top and bottom constraints and frame). Two
/// elements that hold one object (`barrel_objects`, from the sample's
/// graph: for each element the first element holding its object) share
/// it; `null` holds none.
pub(crate) fn load_barrels(
    game: &mut crate::whole_frame::Game,
    value: &Value,
    identity: Option<&Value>,
) -> ReplayResult<()> {
    let recorded = value.as_array().ok_or("barrels")?;
    let firsts = identity.and_then(Value::as_array);
    let mut barrels = Slots::default();
    let mut records = Slots::default();
    for (position, element) in recorded.iter().enumerate() {
        if element.is_null() || is_undefined(element) {
            barrels.set_null(position);
            records.set_null(position);
            continue;
        }
        let first = firsts
            .and_then(|list| list.get(position))
            .and_then(Value::as_u64)
            .and_then(|found| usize::try_from(found).ok());
        if let Some(first) = first.filter(|found| *found < position) {
            barrels.share(position, first).ok_or("a shared barrel")?;
            records.share(position, first).ok_or("a shared barrel")?;
            continue;
        }
        let mut barrel = load_element(element, barrel_slot)?;
        barrel.in_game = !element
            .get(IS_REMOVED)
            .map(flag)
            .transpose()?
            .unwrap_or(false);
        for (name, clip) in parts(&mut barrel) {
            if let Some(part) = element.get(&name) {
                load_part(clip, part).map_err(|error| format!("barrel part {name}: {error}"))?;
            }
        }
        barrels.put(position, barrel);
        records.put(position, load_record(element)?);
    }
    game.world.barrels = barrels;
    game.level.barrels = records;
    Ok(())
}

/// The clip's flag that a removal from the display sets: the clip is no
/// longer a child of `game` ([`Barrel::in_game`]).
const IS_REMOVED: &str = "isRemoved";

/// The recorded keys of the loader's part of a barrel: `tox`, `toy` and
/// the top and bottom constraints, which the sample names as the game
/// does.
const RECORD_KEYS: [&str; 4] = ["tox", "toy", "@ch_top", "@ch_bottom"];

/// The loader's part of a recorded barrel; its frame is the clip's.
fn load_record(element: &Value) -> ReplayResult<BarrelRecord> {
    let mut record = BarrelRecord::default();
    let [tox, toy, top, bottom] = RECORD_KEYS;
    for (key, target) in [
        (tox, &mut record.tox),
        (toy, &mut record.toy),
        (top, &mut record.ch_top),
        (bottom, &mut record.ch_bottom),
    ] {
        if let Some(found) = element.get(key) {
            *target = number(found)?;
        }
    }
    if let Some(found) = element.get("current_frame") {
        record.frame = number(found)?;
    }
    Ok(record)
}

/// The barrels after the frame, element by element (`null` for none),
/// their part clips over the recorded ones and the loader's part.
pub(crate) fn dump_barrels(
    game: &mut crate::whole_frame::Game,
    before: &Value,
    after: &Value,
) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("expected a list")?;
    let after = after.as_array().ok_or("expected a list")?;
    let mut dumped = Vec::new();
    for position in 0..game.world.barrels.len() {
        let wanted = after.get(position).unwrap_or(&Value::Null);
        let Some(barrel) = game.world.barrels.get_mut(position) else {
            dumped.push(Value::Null);
            continue;
        };
        let mut element = dump_element(barrel, before.get(position), wanted, barrel_slot);
        if let Some(fields) = element.as_object_mut() {
            for (name, clip) in parts(barrel) {
                let Some(recorded) = fields.get(&name) else {
                    continue;
                };
                let part = dump_part(clip, object(recorded)?);
                fields.insert(name, part);
            }
            if fields.contains_key(IS_REMOVED) {
                fields.insert(IS_REMOVED.to_owned(), json!(!barrel.in_game));
            }
            if let Some(record) = game.level.barrels.get(position) {
                let [tox, toy, top, bottom] = RECORD_KEYS;
                for (key, number) in [
                    (tox, record.tox),
                    (toy, record.toy),
                    (top, record.ch_top),
                    (bottom, record.ch_bottom),
                ] {
                    if fields.contains_key(key) {
                        fields.insert(key.to_owned(), hex(number));
                    }
                }
            }
        }
        dumped.push(element);
    }
    Ok(Value::Array(dumped))
}

/// The map's start barrels of a match, `mp_startbarrels`, which the frame
/// does not write and which stay as recorded: each one's place, speed and
/// model (`undefined` where the map gave none).
pub(crate) fn load_start_barrels(
    level: &mut pb2_game::map_load::level::Level,
    input: &Map<String, Value>,
) -> ReplayResult<()> {
    let Some(recorded) = input.get("mp_startbarrels") else {
        return Ok(());
    };
    let mut starts = Vec::new();
    for element in recorded.as_array().ok_or("mp_startbarrels")? {
        let model = match element.get("mdl") {
            Some(Value::String(text)) => MapText::Text(text.clone()),
            Some(found) if !is_undefined(found) => {
                return Err(format!("a start barrel's model {found}").into());
            }
            Some(_) | None => MapText::Undefined,
        };
        starts.push(StartBarrel {
            position_horizontal: number(crate::whole_frame::field(
                element,
                "position_horizontal",
            )?)?,
            position_vertical: number(crate::whole_frame::field(element, "position_vertical")?)?,
            tox: number(crate::whole_frame::field(element, "tox")?)?,
            toy: number(crate::whole_frame::field(element, "toy")?)?,
            mdl: model,
        });
    }
    level.mp_startbarrels = starts;
    Ok(())
}
