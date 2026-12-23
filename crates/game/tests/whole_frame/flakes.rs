//! The flakes of snow of the whole frame, the clips `flakes` that
//! `gen_flakes` makes (frame2.js:5764–5847) and `think_of_flakes`
//! moves (5848–5981), into [`pb2_game::flakes::Flakes`]. A clip's
//! `visible` is an accessor over `_visible` (game/scripts/flash.js:622–625);
//! the sampler records both. Which layer a flake was added to
//! ([`Flake::front`]) is not recorded: it is the sign of its depth, which
//! `gen_flakes` only scales by a positive factor (5776, 5836).

use crate::whole_frame::Game;
use crate::whole_frame::objects::{dump_elements, load_elements};
use crate::whole_frame::values::{ReplayResult, Slot, is_undefined};
use pb2_game::flakes::Flake;
use serde_json::Value;

/// The modeled properties of a flake, by recorded name.
fn flake_slot<'target>(flake: &'target mut Flake, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "$oIToр" => Slot::Number(&mut flake.flake_horizontal),
        "$НМIAТ" => Slot::Number(&mut flake.flake_vertical),
        "$HoТp0" => Slot::Number(&mut flake.depth),
        "hit" => Slot::Flag(&mut flake.hit),
        "alpha" => Slot::Number(&mut flake.alpha),
        "s_alpha" => Slot::Number(&mut flake.s_alpha),
        "visible" => Slot::Flag(&mut flake.visible),
        "rotation" => Slot::Number(&mut flake.rotation),
        "tox" => Slot::Number(&mut flake.tox),
        "toy" => Slot::Number(&mut flake.toy),
        "position_horizontal" => Slot::Number(&mut flake.position_horizontal),
        "position_vertical" => Slot::Number(&mut flake.position_vertical),
        "_scale" => Slot::Number(&mut flake.scale),
        "scale_x" => Slot::Number(&mut flake.scale_x),
        "scale_y" => Slot::Number(&mut flake.scale_y),
        "neverhit" => Slot::Flag(&mut flake.neverhit),
        _ => return None,
    })
}

/// The recorded flakes; none where `flakes` is still `undefined`, as it
/// is declared (frame2.js:5723) until it first snows.
pub(crate) fn load_flakes(game: &mut Game, value: &Value) -> ReplayResult<()> {
    if is_undefined(value) {
        game.state.flakes.flakes.clear();
        return Ok(());
    }
    let mut flakes = load_elements(value, flake_slot)?;
    for flake in &mut flakes {
        flake.front = flake.depth < 0.0;
    }
    game.state.flakes.flakes = flakes;
    Ok(())
}

/// The flakes after the frame; `_visible` follows `visible`.
pub(crate) fn dump_flakes(game: &mut Game, before: &Value, after: &Value) -> ReplayResult<Value> {
    if is_undefined(before) {
        if !game.state.flakes.flakes.is_empty() {
            return Err("flakes made where none were".into());
        }
        return Ok(before.clone());
    }
    let mut dumped = dump_elements(&mut game.state.flakes.flakes, before, after, flake_slot)?;
    let Some(elements) = dumped.as_array_mut() else {
        return Err("flakes".into());
    };
    for element in elements {
        let Some(fields) = element.as_object_mut() else {
            continue;
        };
        let shown = fields.get("visible").cloned();
        if let (Some(shown), true) = (shown, fields.contains_key("_visible")) {
            fields.insert("_visible".to_owned(), shown);
        }
    }
    Ok(dumped)
}
