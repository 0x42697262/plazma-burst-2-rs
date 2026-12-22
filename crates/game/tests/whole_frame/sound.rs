//! The sound globals of the whole frame after its [`Event::PlaySound`]
//! events. The crate sends a sound as an event; the sound function
//! (game/scripts/sounds.js) sets, with sound on (`nonmute`) and the game
//! visible, the two volumes `smod` and `smod2` from the sound's screen
//! position and takes the next of `max_channels` channels `last_channel`,
//! whose `s_channel` entry gains the audio player's handlers. Only the
//! sound functions read `last_channel` and `s_channel`; the gravitator's
//! decoration (`update_gravitator_vol`) writes `smod` and `smod2` too,
//! which [`apply_sounds`] leaves alone in a frame that plays no sound.
//! A sound reads `game_scale` and the game clip's position when it plays:
//! the frame's [`Event::ScaleLayers`] and [`Event::PlaceLayers`] set them
//! (frame2.js:38725, 38740).

use crate::whole_frame::values::{ReplayResult, field, hex, number};
use pb2_game::contact::{Event, Events};
use serde_json::{Map, Value};

/// The screen's center, horizontal and vertical, and each ear's offset
/// from it, in pixels.
const SCREEN_CENTER: (f64, f64) = (400.0, 200.0);

/// Each ear's horizontal distance from the screen's center.
const EAR_OFFSET: f64 = 300.0;

/// Write `last_channel`, `smod`, `smod2` and `s_channel` of `actual` as the
/// frame's sounds leave them; nothing when it plays none.
pub(crate) fn apply_sounds(
    events: &Events,
    input: &Map<String, Value>,
    actual: &mut Value,
    expected: &Value,
) -> ReplayResult<()> {
    let is_played = events
        .0
        .iter()
        .any(|event| matches!(event, Event::PlaySound(..)));
    if !is_played {
        return Ok(());
    }
    let Some(recorded) = input.get("last_channel") else {
        return Ok(());
    };
    let is_playing = input.get("nonmute").and_then(Value::as_bool) == Some(true)
        && input
            .get("game")
            .and_then(|game| game.get("visible"))
            .and_then(Value::as_bool)
            == Some(true);
    if !is_playing {
        return Ok(());
    }
    let mut channel = number(recorded)?;
    let mut volumes = None;
    let limit = number(field_of(input, "max_channels")?)?;
    let face = number(field_of(input, "dist_to_face")?)?;
    let mut scale = number(field_of(input, "game_scale")?)?;
    let game = field_of(input, "game")?;
    let mut game_horizontal = number(field(game, "position_horizontal")?)?;
    let mut game_vertical = number(field(game, "position_vertical")?)?;
    let distance = |horizontal: f64, vertical: f64| {
        pb2_js_number::js_sqrt(horizontal * horizontal + vertical * vertical + face * face)
    };
    let (center_horizontal, center_vertical) = SCREEN_CENTER;
    for event in &events.0 {
        let (horizontal, vertical) = match *event {
            Event::ScaleLayers(zoom) => {
                scale = zoom;
                continue;
            }
            Event::PlaceLayers(placed_horizontal, placed_vertical, _) => {
                game_horizontal = placed_horizontal;
                game_vertical = placed_vertical;
                continue;
            }
            Event::PlaySound(_, horizontal, vertical) => (horizontal, vertical),
            _ => continue,
        };
        let screen_horizontal = horizontal * scale + game_horizontal - center_horizontal;
        let screen_vertical = vertical * scale + game_vertical - center_vertical;
        volumes = Some((
            face / distance(screen_horizontal - EAR_OFFSET, screen_vertical),
            face / distance(screen_horizontal + EAR_OFFSET, screen_vertical),
        ));
        channel += 1.0;
        if channel >= limit {
            channel = 0.0;
        }
    }
    let Some(fields) = actual.as_object_mut() else {
        return Err("the globals are not an object".into());
    };
    fields.insert("last_channel".to_owned(), hex(channel));
    if let Some((right, left)) = volumes {
        fields.insert("smod".to_owned(), hex(right));
        fields.insert("smod2".to_owned(), hex(left));
    }
    if let Some(channels) = expected.get("s_channel") {
        fields.insert("s_channel".to_owned(), channels.clone());
    }
    Ok(())
}

/// The recorded global `key`.
fn field_of<'value>(input: &'value Map<String, Value>, key: &str) -> ReplayResult<&'value Value> {
    input
        .get(key)
        .ok_or_else(|| format!("missing global {key}").into())
}
