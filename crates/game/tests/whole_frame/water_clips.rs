//! The water clips `water_clips` (`$НсОТе`, frame2.js:11098), into
//! [`pb2_game::map_load::level::Level::water_clips`]: each clip's `x` and
//! `y`, which case 392 moves; the rest of a clip keeps its recorded value.
use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, hex, list, number, object};
use pb2_game::map_load::level::WaterClipState;
use serde_json::Value;

/// The global.
pub(crate) const WATER_CLIPS: &str = "water_clips";

/// One recorded clip's place.
fn load_clip(recorded: &Value) -> ReplayResult<WaterClipState> {
    let fields = object(recorded)?;
    let read = |key: &str| -> ReplayResult<f64> {
        number(
            fields
                .get(key)
                .ok_or_else(|| format!("a water clip with no {key}"))?,
        )
    };
    Ok(WaterClipState {
        position_horizontal: read("position_horizontal")?,
        position_vertical: read("position_vertical")?,
        look: None,
    })
}

/// Load the recorded clips.
pub(crate) fn load(game: &mut Game, value: &Value) -> ReplayResult<()> {
    game.level.water_clips = list(value, load_clip)?;
    Ok(())
}

/// The clips after the call: each recorded clip with its `x` and `y` read
/// back, a clip the game no longer has left out.
pub(crate) fn dump(game: &Game, before: &Value) -> ReplayResult<Value> {
    let recorded = before.as_array().ok_or("water_clips")?;
    let mut dumped = Vec::new();
    for (clip, earlier) in game.level.water_clips.iter().zip(recorded) {
        let mut fields = object(earlier)?.clone();
        if fields.contains_key("position_horizontal") {
            fields.insert(
                "position_horizontal".to_owned(),
                hex(clip.position_horizontal),
            );
        }
        if fields.contains_key("position_vertical") {
            fields.insert("position_vertical".to_owned(), hex(clip.position_vertical));
        }
        dumped.push(Value::Object(fields));
    }
    Ok(Value::Array(dumped))
}
