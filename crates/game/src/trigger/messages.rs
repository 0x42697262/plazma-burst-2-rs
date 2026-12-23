//! Actions that end the mission as failed and show text: a dialog line in
//! the chat and the hint.
use crate::contact::{Event, LevelEnd, Sound, StrValue};
use crate::level_variables::{replace_with_variables, set_hint};
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::{Action, Game, Stop};
use alloc::format;
use alloc::string::String;

/// The speaker of the colors `"0"` to `"4"`; `$ooo1T`, the declared
/// value of the global, which nothing assigns.
///
/// Original: `$IAHе`, game/scripts/frame2.js:2394–2394
const COMPUTER_NAME: &str = "Battlesuit AI Module";

/// The player's name in a match or when it has none.
///
/// Original: literal in `dialog_say`, game/scripts/frame2.js:43734–43734
const MARINE_NAME: &str = "Marine";

/// `noir_name` (`$O0рсc`), never assigned after its declaration.
///
/// Original: `$O0рсc`, game/scripts/frame2.js:2395–2395
const NOIR_NAME: &str = "Noir Lime";

/// `proxy_name` (`$0АIcc`), never assigned after its declaration.
///
/// Original: `$0АIcc`, game/scripts/frame2.js:2396–2396
const PROXY_NAME: &str = "Proxy";

/// The speaker of color `"4"`.
///
/// Original: literal in `dialog_say`, game/scripts/frame2.js:43751–43751
const CIVIL_SECURITY_NAME: &str = "Civil Security";

/// The colors `"0"` to `"4"` and their text colors.
///
/// Original: literals in `dialog_say`, game/scripts/frame2.js:43725–43751
const COLORS: [(&str, &str); 5] = [
    ("0", "#AADDFF"),
    ("1", "#AAFFAA"),
    ("2", "#DDFFAA"),
    ("3", "#FFAAFF"),
    ("4", "#FFAAAA"),
];

/// Case 9: the mission fails with text A, which `last_error` takes with
/// the level variables written in; a match is left.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:389–405
pub(crate) fn fail_mission(game: &mut Game, action: Action) -> Result<(), Stop> {
    game.state.darkness_visible = true;
    let first = read(game.level, action, Side::First, 397)?;
    let text = first.to_text().ok_or(Stop::Untranslated(397))?;
    let last_error = replace_with_variables(&game.state.level_variables, &text);
    game.events
        .push(Event::Trigger(TriggerEvent::LastError(last_error)));
    game.state.level_end_force = LevelEnd::Failed;
    if game.state.mp_mode {
        game.events.push(Event::Trigger(TriggerEvent::Disconnect));
        game.state.mp_mode = false;
    }
    Ok(())
}

/// `$оeoce(str)` of a target: its first statement makes the value text
/// (`str+""`), then [`crate::map_load::decor::decoded_text`] turns the
/// entities back.
///
/// Original: `$оeoce`, game/scripts/libs/tools.js:556–557
fn unescape(value: &TargetValue, line: u32) -> Result<String, Stop> {
    let text = value.to_text().ok_or(Stop::Untranslated(line))?;
    Ok(crate::map_load::decor::decoded_text(&text))
}

/// Case 42: the dialog line A, spoken in color B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1317–1320
pub(crate) fn say(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 1318)?;
    let text = unescape(&first, 1318)?;
    let second = read(game.level, action, Side::Second, 1318)?;
    let color = second.to_text().ok_or(Stop::Untranslated(1318))?;
    dialog_say(game, &text, color).ok_or(Stop::Thrown(1318))
}

/// Show text `said` in the chat in color `color`: the colors `"0"` to
/// `"4"` name a speaker and a color; the global `str` keeps the line,
/// which [`crate::chat_message::chat_new_message`] shows. `None` where the
/// original throws.
///
/// Original: `$оеIТМ`, game/scripts/frame2.js:43718–43767
/// Flash: `DialogSay`
fn dialog_say(game: &mut Game, said: &str, color: String) -> Option<()> {
    let mut color = color;
    let mut speaker = String::new();
    game.state.str_value = Some(StrValue::Text(String::new()));
    for (code, (named, text_color)) in COLORS.iter().enumerate() {
        if color == *named {
            color = String::from(*text_color);
            speaker = speaker_of(game, code);
            game.state.str_value = Some(StrValue::Text(speaker.clone()));
        }
    }
    let said = replace_with_variables(&game.state.level_variables, said);
    let line = if speaker.is_empty() {
        format!("<font color='{color}'>{said}</font>")
    } else {
        format!("<font color='#FFFFFF'>{speaker}</font>: <font color='{color}'>{said}</font>")
    };
    game.state.str_value = Some(StrValue::Text(line.clone()));
    if game.state.sound_mix.nonmute {
        crate::chat_message::chat_new_message(game.state, game.events, &line)?;
        game.events.push(Event::PlaySoundFull(Sound::Chat));
    }
    Some(())
}

/// The speaker of color code `code`, 0 to 4.
fn speaker_of(game: &Game, code: usize) -> String {
    let nickname = &game.state.main_timeline.load_input.nickname;
    let name = match code {
        0 => COMPUTER_NAME,
        1 if game.state.mp_mode || nickname.is_empty() => MARINE_NAME,
        1 => nickname.as_str(),
        2 => NOIR_NAME,
        3 => PROXY_NAME,
        _ => CIVIL_SECURITY_NAME,
    };
    String::from(name)
}

/// Case 43: the hint becomes A, or none for `"0"`; with hints off, only
/// a custom map shows it.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1321–1328
pub(crate) fn hint(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 1323)?;
    if first.loosely_equals_text("0") {
        set_hint(game.state, "");
    } else if game.state.hints || game.state.force_custom_map {
        let text = first.to_text().ok_or(Stop::Untranslated(1327))?;
        set_hint(game.state, &text);
    }
    Ok(())
}
