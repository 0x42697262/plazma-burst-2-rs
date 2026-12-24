//! The health box `hp_box`, a display global the loader keeps as
//! recorded: the frame's one plain write to it, the trailing bar's `x`
//! (`hp_box.hp_over.x = hp_box.hp.x`, frame2.js:41316), comes from
//! [`pb2_game::hud::Hud::health_trail_horizontal`].

use crate::whole_frame::values::{ReplayResult, script_json, script_value};
use pb2_game::contact::State;
use serde_json::{Map, Value};

/// The recorded health box global.
const HEALTH_BOX: &str = "hp_box";

/// Its trailing bar.
const TRAIL: &str = "hp_over";

/// The bar's `x`, by the name the samples give it.
const HORIZONTAL: &str = "position_horizontal";

/// Load the trailing bar's `x` where the recorded bar has one.
pub(crate) fn load_trail(state: &mut State, input: &Map<String, Value>) -> ReplayResult<()> {
    let recorded = input
        .get(HEALTH_BOX)
        .and_then(|found| found.get(TRAIL))
        .and_then(|found| found.get(HORIZONTAL));
    state.hud.health_trail_horizontal = recorded.map(script_value).transpose()?;
    Ok(())
}

/// Write the trailing bar's `x` into the dumped health box once the frame
/// has given the bar one.
pub(crate) fn apply_trail(state: &State, actual: &mut Value) {
    let Some(written) = state.hud.health_trail_horizontal else {
        return;
    };
    let bar = actual
        .get_mut(HEALTH_BOX)
        .and_then(|found| found.get_mut(TRAIL))
        .and_then(Value::as_object_mut);
    if let Some(bar) = bar {
        bar.insert(HORIZONTAL.to_owned(), script_json(written));
    }
}
