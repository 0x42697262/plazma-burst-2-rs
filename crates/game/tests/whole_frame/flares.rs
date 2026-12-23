//! The lens flares of the whole frame, the clips `flare` that `load_map`
//! puts at each lamp with a flare (frame2.js:12887–12902), into
//! [`pb2_game::flare::Flares`]: a flare's position, opacity and
//! `visible`, and those of its five ghosts `f2` to `f6`. A clip's
//! `visible` is an accessor over `_visible` (game/scripts/flash.js:622–625);
//! the sampler records both.

use crate::whole_frame::Game;
use crate::whole_frame::values::{
    ReplayResult, Slot, dump_slot_over, field, list, load_slot, object,
};
use pb2_game::flare::{Flare, FlareGhost, GHOSTS};
use serde_json::{Map, Value};

/// The ghost clips' names, `f2` to `f6`, in the order of
/// [`Flare::ghosts`].
const GHOST_NAMES: [&str; GHOSTS] = ["f2", "f3", "f4", "f5", "f6"];

/// The modeled properties of a flare's clip.
fn flare_slot<'target>(flare: &'target mut Flare, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "position_horizontal" => Slot::Number(&mut flare.position_horizontal),
        "position_vertical" => Slot::Number(&mut flare.position_vertical),
        "alpha" => Slot::Number(&mut flare.alpha),
        "visible" => Slot::Flag(&mut flare.visible),
        _ => return None,
    })
}

/// The modeled properties of a ghost's clip.
fn ghost_slot<'target>(ghost: &'target mut FlareGhost, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "position_horizontal" => Slot::Number(&mut ghost.position_horizontal),
        "position_vertical" => Slot::Number(&mut ghost.position_vertical),
        "visible" => Slot::Flag(&mut ghost.visible),
        _ => return None,
    })
}

/// One recorded flare and its ghosts.
fn load_flare(recorded: &Value) -> ReplayResult<Flare> {
    let mut flare = Flare::default();
    for (key, value) in object(recorded)? {
        if let Some(slot) = flare_slot(&mut flare, key) {
            load_slot(slot, value).map_err(|error| format!("flare {key}: {error}"))?;
        }
    }
    for (ghost, name) in flare.ghosts.iter_mut().zip(GHOST_NAMES) {
        for (key, value) in object(field(recorded, name)?)? {
            if let Some(slot) = ghost_slot(ghost, key) {
                load_slot(slot, value).map_err(|error| format!("flare {name}.{key}: {error}"))?;
            }
        }
    }
    Ok(flare)
}

/// The recorded flares.
pub(crate) fn load_flares(game: &mut Game, value: &Value) -> ReplayResult<()> {
    game.world.flares.flare = list(value, load_flare)?;
    Ok(())
}

/// The properties of one clip after the frame: each modeled one read
/// back, `_visible` following `visible`, any other as it was before.
fn dump_clip(
    before: &Map<String, Value>,
    after: &Map<String, Value>,
    mut modeled: impl FnMut(&str) -> Option<Value>,
) -> Map<String, Value> {
    let mut fields = before.clone();
    for key in after.keys() {
        if let Some(found) = modeled(key) {
            fields.insert(key.clone(), found);
        }
    }
    if let Some(shown) = fields.get("visible").cloned()
        && fields.contains_key("_visible")
    {
        fields.insert("_visible".to_owned(), shown);
    }
    fields
}

/// The flares after the frame.
pub(crate) fn dump_flares(game: &mut Game, before: &Value, after: &Value) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("flare")?;
    let after = after.as_array().ok_or("flare")?;
    let mut dumped = Vec::new();
    for (position, flare) in game.world.flares.flare.iter_mut().enumerate() {
        let earlier = object(before.get(position).ok_or("flare made")?)?;
        let later = object(after.get(position).ok_or("flare removed")?)?;
        let mut fields = dump_clip(earlier, later, |key| {
            flare_slot(flare, key)
                .map(|slot| dump_slot_over(slot, earlier.get(key), later.get(key)))
        });
        for (ghost, name) in flare.ghosts.iter_mut().zip(GHOST_NAMES) {
            let ghost_before = object(field(&Value::Object(earlier.clone()), name)?)?.clone();
            let ghost_after = object(field(&Value::Object(later.clone()), name)?)?.clone();
            let ghost_fields = dump_clip(&ghost_before, &ghost_after, |key| {
                ghost_slot(ghost, key)
                    .map(|slot| dump_slot_over(slot, ghost_before.get(key), ghost_after.get(key)))
            });
            fields.insert(name.to_owned(), Value::Object(ghost_fields));
        }
        dumped.push(Value::Object(fields));
    }
    Ok(Value::Array(dumped))
}
