//! Actions that change a decoration.
use crate::contact::Event;
use crate::map_load::decor::{
    CUSTOM_PREFIX, DECOR_LABELS, ON_MOVE_FRAMES, frame_of, has_frame_label, make_text_field,
    move_decor,
};
use crate::script_text::{after_first_unit, starts_with_unit, utf16_length};
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;

/// `stage.currentFrameLabel` of a decoration's clip: the label it went to
/// with `gotoAndStop`, where the clip has it; otherwise the clip never
/// left frame 1 (flash.js:676), whose label is the first of
/// [`DECOR_LABELS`]: `gotoAndStop` with a label the clip lacks keeps the
/// frame (flash.js:995–1006), as for a custom image's `"null"`.
fn current_label(label: &str) -> &str {
    if has_frame_label(label) {
        return label;
    }
    DECOR_LABELS.first().copied().unwrap_or_default()
}

/// The property key a value names: `label_to_frame[v]`. `None` for a
/// method, whose source text is not kept.
fn label_key(value: &TargetValue) -> Option<String> {
    value.to_text()
}

/// `decor.currentFrameLabel !== v`: a text compares as text; any other
/// value differs from the label, which is always a text.
fn differs_from_label(value: &TargetValue, label: &str) -> bool {
    match value {
        TargetValue::Text(text) => text != label,
        TargetValue::Undefined | TargetValue::Number(_) | TargetValue::Method => true,
    }
}

/// Case 34: decoration A shows the frame labeled B, or, for a model
/// `c<id>`, the custom image `id` on its bitmap.
///
/// `$ОApеl`, which the case calls where the decoration has it
/// (actions.js:1154–1155), is assigned nowhere in game/scripts: it is
/// always `undefined`, and the call never runs. The bitmap's new
/// `BitmapData`, its smoothing and the image's callback that fills it
/// (1186–1201), and `SpriteSheets.$сOАMe`, which clears the cached
/// occlusion radius of the clip, its parents and children
/// (spritesheets.js:435–455), are display: [`TriggerEvent::DecorBitmap`]
/// and [`TriggerEvent::DecorShapes`].
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1140–1214
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn set_decor_model(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 1143)?.parse_integer();
    let at = first.slot().ok_or(Stop::Thrown(1145))?;
    let index = first.to_number();
    let second = read(game.level, action, Side::Second, 1145)?;
    let key = label_key(&second).ok_or(Stop::Untranslated(1147))?;
    let record = game.level.decors.get(at).ok_or(Stop::Thrown(1145))?;
    let shows_other = differs_from_label(&second, current_label(&record.label));
    let shows_bitmap = has_frame_label(&key) && record.bitmap_visible;
    if !(shows_other || shows_bitmap) {
        return Ok(());
    }
    if has_frame_label(&key) {
        if !matches!(second, TargetValue::Text(_)) {
            return Err(Stop::Untranslated(1159));
        }
        let record = game.level.decors.get_mut(at).ok_or(Stop::Thrown(1159))?;
        record.label.clone_from(&key);
        let frame = frame_of(&key);
        make_text_field(record, frame);
        record.on_move = frame.is_some_and(|number| ON_MOVE_FRAMES.contains(&number));
        if record.on_move {
            move_decor(record, frame);
        }
        crate::gravitator_sound::follow_gravitator_frame(game.level, at);
        let record = game.level.decors.get_mut(at).ok_or(Stop::Thrown(1160))?;
        record.bitmap_visible = false;
        game.events
            .push(Event::Trigger(TriggerEvent::DecorFrame(index, key)));
    } else {
        let record = game.level.decors.get_mut(at).ok_or(Stop::Thrown(1164))?;
        record.bitmap_visible = true;
        let model = match &second {
            TargetValue::Text(text) => Some(text.clone()),
            TargetValue::Number(_) => None,
            TargetValue::Undefined => return Err(Stop::Thrown(1169)),
            TargetValue::Method => return Err(Stop::Untranslated(1169)),
        };
        if let Some(model) = model {
            if utf16_length(&model) > 1 {
                if starts_with_unit(&model, CUSTOM_PREFIX) {
                    let id = TargetValue::Text(after_first_unit(&model))
                        .parse_integer()
                        .to_number();
                    set_bitmap_image(game, at, index, id)?;
                }
            }
        }
    }
    game.events
        .push(Event::Trigger(TriggerEvent::DecorShapes(index)));
    Ok(())
}

/// The custom image `id` on decoration `at`'s bitmap, unless it already
/// shows it; an id that is not a number throws (actions.js:1178–1181),
/// and so does an id no custom image has (`$сМсlc`, frame2.js:692–702).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1172–1203
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn set_bitmap_image(game: &mut Game, at: usize, index: f64, id: f64) -> Result<(), Stop> {
    let record = game.level.decors.get(at).ok_or(Stop::Thrown(1174))?;
    if record.bitmap_image == Some(id) {
        return Ok(());
    }
    if id.is_nan() {
        return Err(Stop::Thrown(1180));
    }
    let image = game
        .level
        .custom_images
        .iter()
        .copied()
        .find(|known| *known == id)
        .ok_or(Stop::Thrown(1184))?;
    let record = game.level.decors.get_mut(at).ok_or(Stop::Thrown(1188))?;
    record.bitmap_image = Some(id);
    game.events
        .push(Event::Trigger(TriggerEvent::DecorBitmap(index, image)));
    Ok(())
}
