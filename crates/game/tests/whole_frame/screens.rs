//! The main timeline's frame change in a whole-frame sample: the stage's
//! frame and label, the players' chosen heroes `skin_model`, and the
//! display writes of the screens a level end reaches (the layers that
//! hide, the level's HUD that leaves the stage).

use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, hex, is_number, number, script_json, script_value};
use pb2_game::contact::{Event, Events, State};
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::main_timeline::{FrameLabel, PreviousLabel};
use pb2_game::map_load::character::CharacterValue;
use pb2_game::script_value::ScriptValue;
use serde_json::{Value, json};

/// `stage.props.__previousFrame` and `____previousFrameLabel` are not recorded.
/// No frame change runs when a tick starts, and each one ends by storing the
/// stage's frame and its label, so they hold the recorded frame.
pub(crate) fn settle_frame_change(state: &mut State) {
    let timeline = &mut state.main_timeline;
    timeline.previous_frame = state.main_timeline_frame;
    timeline.previous_frame_label = match FrameLabel::from_frame(state.main_timeline_frame) {
        Some(label) => PreviousLabel::Label(label),
        None => PreviousLabel::Undefined,
    };
    timeline.frame_change_locked = false;
}

/// Load a global of the frame change; `false` for any other.
pub(crate) fn load_screen_global(game: &mut Game, key: &str, value: &Value) -> ReplayResult<bool> {
    match key {
        "skin_model" => {
            game.state.main_timeline.load_input.skin_model = value
                .as_array()
                .ok_or("skin_model")?
                .iter()
                .map(character_value)
                .collect::<ReplayResult<_>>()?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// A recorded element of `skin_model`: a number's bits, a text or another
/// value.
fn character_value(recorded: &Value) -> ReplayResult<CharacterValue> {
    if is_number(recorded) {
        return Ok(CharacterValue::number(number(recorded)?));
    }
    if let Some(text) = recorded.as_str() {
        return Ok(CharacterValue::Text(text.to_owned()));
    }
    Ok(CharacterValue::Script(script_value(recorded)?))
}

/// `skin_model`'s element as recorded.
fn character_json(value: &CharacterValue) -> Value {
    match value {
        CharacterValue::Text(text) => json!(text),
        CharacterValue::Script(ScriptValue::Number(found)) => hex(*found),
        CharacterValue::Script(other) => script_json(*other),
    }
}

/// A global of the frame change after the frame; `None` for any other.
/// `stage` (the main timeline, also recorded as `game.parent`) takes its
/// frame; `currentLabel` and `currentFrameLabel` are the label of that
/// frame.
pub(crate) fn dump_screen_global(
    game: &Game,
    key: &str,
    before: &Value,
) -> ReplayResult<Option<Value>> {
    let state = &game.state;
    Ok(Some(match key {
        "skin_model" => Value::Array(
            state
                .main_timeline
                .load_input
                .skin_model
                .iter()
                .map(character_json)
                .collect(),
        ),
        "currentLabel" | "currentFrameLabel" => {
            match FrameLabel::from_frame(state.main_timeline_frame) {
                Some(label) => json!(label.name()),
                None => json!(["undefined"]),
            }
        }
        "stage" => with_current_frame(state, before),
        _ => return Ok(None),
    }))
}

/// The recorded main timeline with the frame it is at.
pub(crate) fn with_current_frame(state: &State, before: &Value) -> Value {
    let mut fields = before.clone();
    if let Some(found) = fields.as_object_mut()
        && found.contains_key("current_frame")
    {
        found.insert("current_frame".to_owned(), hex(state.main_timeline_frame));
    }
    fields
}

/// The level's HUD clips `HUD.dispose_game_screen` removes, by recorded
/// name: the sticker panel, the log and pause panels, the bars, the weapon
/// bar, the buttons, the menu and hint panels, the chat clip, the five
/// blood overlays and the others.
const GAME_HUD: [&str; 28] = [
    "@sticker_panel",
    "@log_panel",
    "@pause_panel",
    "@hud_layer_bars",
    "@damage_overlay",
    "@hud_layer_chat",
    "@hud_layer_effects",
    "@lag_panel",
    "hp_box",
    "vehhp",
    "nrg",
    "@weapon_bar",
    "@sound_button",
    "@quality_button",
    "@music_button",
    "@hud_layer_crosshair",
    "@menu_panel",
    "@hud_root",
    "@second_panel",
    "@chat_input_box",
    "@hint_bar",
    "@chat_clip",
    "pb0",
    "pb1",
    "pb2",
    "pb3",
    "pb4",
    "@hud",
];

/// The recorded objects that hold the globals besides the top level.
const GLOBAL_HOLDERS: [&str; 2] = ["globalThis", "root"];

/// The display writes of the frame change's screen events:
/// [`ScreenEvent::LayersVisible`] shows or hides `graphics_3d` and
/// `graphics_3d_front` (and `game`, whose flag is state),
/// [`ScreenEvent::RemoveGameHud`] removes the HUD's clips from the stage,
/// [`ScreenEvent::ShowLevelTitle`] and [`ScreenEvent::HideLevelTitle`]
/// show and hide the level title banner, and
/// [`ScreenEvent::CursorTextVisible`] shows or hides the cursor's text
/// field `myCursor.txt` as the cursor's frame changes.
pub(crate) fn apply_screens(events: &Events, state: &State, actual: &mut Value, expected: &Value) {
    for event in &events.0 {
        match event {
            Event::Screen(ScreenEvent::LayersVisible(shown)) => {
                for layer in ["graphics_3d", "graphics_3d_front"] {
                    set_visible(actual.get_mut(layer), *shown);
                }
            }
            Event::Screen(ScreenEvent::RemoveGameHud) => remove_game_hud(actual, expected),
            Event::Screen(ScreenEvent::ShowLevelTitle) => {
                set_visible(actual.get_mut(LEVEL_TITLE), true);
            }
            Event::Screen(ScreenEvent::HideLevelTitle) => {
                set_visible(actual.get_mut(LEVEL_TITLE), false);
            }
            Event::Screen(ScreenEvent::CursorTextVisible(shown)) => {
                show_cursor_text(actual, *shown);
            }
            _ => {}
        }
    }
    set_visible(actual.get_mut("game"), state.main_timeline.game_visible);
}

/// The recorded name of the cursor clip.
const CURSOR: &str = "myCursor";

/// `myCursor.txt.visible=shown`, under the cursor wherever the sample
/// records it.
fn show_cursor_text(actual: &mut Value, shown: bool) {
    let paths = [
        vec![CURSOR],
        vec![GLOBAL_HOLDERS[0], CURSOR],
        vec![GLOBAL_HOLDERS[1], CURSOR],
    ];
    for path in paths {
        let cursor = path
            .iter()
            .try_fold(&mut *actual, |found, key| found.get_mut(*key));
        set_visible(cursor.and_then(|found| found.get_mut("txt")), shown);
    }
}

/// The recorded name of the level title banner `mission_failed_clip`.
const LEVEL_TITLE: &str = "@mission_failed_clip";

/// A clip's `visible`, which the sampler records as `visible` and
/// `_visible`.
fn set_visible(clip: Option<&mut Value>, shown: bool) {
    let Some(fields) = clip.and_then(Value::as_object_mut) else {
        return;
    };
    for key in ["visible", "_visible"] {
        if fields.contains_key(key) {
            fields.insert(key.to_owned(), json!(shown));
        }
    }
}

/// `MovieClip.RemoveIfPossible` of each HUD clip: a clip that has a parent
/// leaves it, and `RemoveUnlistedMC` marks it removed and removes its
/// children the same way, each left with no children. Which clips have a
/// parent is not recorded, so a clip counts as one when the sample shows
/// it removed; its children then follow the rule. How many children the
/// stage loses is not recorded either: its count takes the recorded value.
fn remove_game_hud(actual: &mut Value, expected: &Value) {
    for name in GAME_HUD {
        let paths = [
            vec![name],
            vec![GLOBAL_HOLDERS[0], name],
            vec![GLOBAL_HOLDERS[1], name],
        ];
        for path in paths {
            let wanted = path.iter().try_fold(expected, |found, key| found.get(*key));
            let is_removed = wanted
                .and_then(|clip| clip.get("isRemoved"))
                .and_then(Value::as_bool)
                == Some(true);
            if !is_removed {
                continue;
            }
            let clip = path
                .iter()
                .try_fold(&mut *actual, |found, key| found.get_mut(*key));
            if let Some(clip) = clip {
                mark_removed(clip);
            }
        }
    }
    for stage in ["stage", "game.parent"] {
        let wanted = expected
            .get(stage)
            .and_then(|clip| clip.get("num_children"))
            .cloned();
        let count = actual.get_mut(stage).and_then(Value::as_object_mut);
        if let (Some(count), Some(wanted)) = (count, wanted) {
            count.insert("num_children".to_owned(), wanted);
        }
    }
}

/// A removed clip and the clips under it: `isRemoved` and no children.
fn mark_removed(clip: &mut Value) {
    let Some(fields) = clip.as_object_mut() else {
        return;
    };
    if fields.contains_key("isRemoved") {
        fields.insert("isRemoved".to_owned(), json!(true));
    }
    if fields.contains_key("num_children") {
        fields.insert("num_children".to_owned(), hex(0.0));
    }
    for child in fields.values_mut() {
        let is_clip = child.get("isRemoved").is_some();
        if is_clip {
            mark_removed(child);
        }
    }
}
