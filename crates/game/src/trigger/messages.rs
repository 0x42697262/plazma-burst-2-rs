//! Actions that end the mission as failed and show text: a dialog line in
//! the chat and the hint.
use crate::contact::{Event, Events, LevelEnd, Sound, State, StrValue};
use crate::level_variables::{replace_with_variables, set_hint};
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::{Action, Game, Stop};
use alloc::format;
use alloc::string::String;

/// The speaker of the colors `"0"` to `"4"`; `computer_name`, the
/// declared value of the global, which nothing assigns.
const COMPUTER_NAME: &str = "Battlesuit AI Module";

/// The player's name in a match or when it has none.
const MARINE_NAME: &str = "Marine";

/// `noir_name`, never assigned after its declaration.
const NOIR_NAME: &str = "Noir Lime";

/// `proxy_name`, never assigned after its declaration.
const PROXY_NAME: &str = "Proxy";

/// The speaker of color `"4"`.
const CIVIL_SECURITY_NAME: &str = "Civil Security";

/// The colors `"0"` to `"4"` and their text colors.
const COLORS: [(&str, &str); 5] = [
    ("0", "#AADDFF"),
    ("1", "#AAFFAA"),
    ("2", "#DDFFAA"),
    ("3", "#FFAAFF"),
    ("4", "#FFAAAA"),
];

/// Case 9: the mission fails with text A, which `last_error` takes with
/// the level variables written in; a match is left.
pub(crate) fn fail_mission(game: &mut Game, action: Action) -> Result<(), Stop> {
    game.state.darkness_visible = true;
    let first = read(game.level, action, Side::First, Site::FailMission)?;
    let text = first
        .to_text()
        .ok_or(Stop::Untranslated(Site::FailMission))?;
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

/// `unescape(str)` of a target: its first statement makes the value
/// text (`str+""`), then [`crate::map_load::decor::decoded_text`]
/// turns the entities back.
fn unescape(value: &TargetValue, line: Site) -> Result<String, Stop> {
    let text = value.to_text().ok_or(Stop::Untranslated(line))?;
    Ok(crate::map_load::decor::decoded_text(&text))
}

/// Case 42: the dialog line A, spoken in color B.
pub(crate) fn say(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::Say)?;
    let text = unescape(&first, Site::Say)?;
    let second = read(game.level, action, Side::Second, Site::Say)?;
    let color = second.to_text().ok_or(Stop::Untranslated(Site::Say))?;
    dialog_say(game.state, game.events, &text, color).ok_or(Stop::Thrown(Site::Say))
}

/// Show text `said` in the chat in color `color`: the colors `"0"` to
/// `"4"` name a speaker and a color; the global `str` keeps the line,
/// which [`crate::chat_message::chat_new_message`] shows. `None` where the
/// original throws.
pub(crate) fn dialog_say(
    state: &mut State,
    events: &mut Events,
    said: &str,
    color: String,
) -> Option<()> {
    let mut color = color;
    let mut speaker = String::new();
    state.str_value = Some(StrValue::Text(String::new()));
    for (code, (named, text_color)) in COLORS.iter().enumerate() {
        if color == *named {
            color = String::from(*text_color);
            speaker = speaker_of(state, code);
            state.str_value = Some(StrValue::Text(speaker.clone()));
        }
    }
    let said = replace_with_variables(&state.level_variables, said);
    let line = if speaker.is_empty() {
        format!("<font color='{color}'>{said}</font>")
    } else {
        format!("<font color='#FFFFFF'>{speaker}</font>: <font color='{color}'>{said}</font>")
    };
    state.str_value = Some(StrValue::Text(line.clone()));
    if state.sound_mix.nonmute {
        crate::chat_message::chat_new_message(state, events, &line)?;
        crate::positioned_sound::play_sound_full(state, events, Sound::Chat)?;
    }
    Some(())
}

/// The speaker of color code `code`, 0 to 4.
fn speaker_of(state: &State, code: usize) -> String {
    let nickname = &state.main_timeline.load_input.nickname;
    let name = match code {
        0 => COMPUTER_NAME,
        1 if state.mp_mode || nickname.is_empty() => MARINE_NAME,
        1 => nickname.as_str(),
        2 => NOIR_NAME,
        3 => PROXY_NAME,
        _ => CIVIL_SECURITY_NAME,
    };
    String::from(name)
}

/// Case 43: the hint becomes A, or none for `"0"`; with hints off, only
/// a custom map shows it.
pub(crate) fn hint(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::Hint1)?;
    if first.loosely_equals_text("0") {
        set_hint(game.state, "");
    } else if game.state.hints || game.state.force_custom_map {
        let text = first.to_text().ok_or(Stop::Untranslated(Site::Hint2))?;
        set_hint(game.state, &text);
    }
    Ok(())
}

/// The level of the switch voice of case 41, level 41.
const SWITCH_LEVEL: f64 = 40.0;

/// The voice line after which the switch nearest the player lights up.
const SWITCH_LINE: &str = "t_switch2";

/// The region a pressed switch has, `use_on` 1.
const SWITCH_REGION: f64 = 1.0;

/// The state a lit switch takes.
const LIT_SWITCH: f64 = 3.0;

/// The sound `dialog_talk` plays where the line's `try` threw.
const DENIED_SOUND: &str = "t_switch_denied";

/// `dialog_talk(name)`: with sound on, in a `try`, the talker's channel
/// `talkerch` stops (which throws where it is `null` or `undefined`) and
/// takes the play of the library's sound `name`
/// ([`TriggerEvent::Voice`]): a channel where its data is decoded, `null`
/// where it is not or the sound list is not read yet; a name the list
/// does not hold throws once it is read, and a member of
/// `Object.prototype` (no sound object) always. The `catch` reports the error
/// ([`TriggerEvent::TalkError`]) and the channel takes the play of
/// `t_switch_denied` instead.
fn dialog_talk(game: &mut Game, name: String) {
    use crate::sound_library::TalkerChannel;
    if !game.state.sound_mix.nonmute {
        return;
    }
    let library = &game.state.sound_library;
    let stops = matches!(
        game.state.talkerch,
        TalkerChannel::Silent | TalkerChannel::Playing
    );
    let is_listed = crate::sound_library::is_library_sound(&name);
    let is_member = crate::sound_library::is_prototype_member(&name);
    let throws = !stops || is_member || (library.structure_loaded && !is_listed);
    if !throws {
        let channel = TalkerChannel::played(library, &name);
        game.events.push(Event::Trigger(TriggerEvent::Voice(name)));
        game.state.talkerch = channel;
        return;
    }
    game.events.push(Event::Trigger(TriggerEvent::TalkError));
    game.state.talkerch = TalkerChannel::played(&game.state.sound_library, DENIED_SOUND);
    game.events
        .push(Event::Trigger(TriggerEvent::Voice(String::from(
            DENIED_SOUND,
        ))));
}

/// Case 41: the voice line A plays; on level 41 of the campaign, the line
/// `t_switch2` lights the switch region (`use_on` 1) nearest the local
/// player, and throws without one.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn talk(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::Talk1)?;
    dialog_talk(
        game,
        first.to_text().ok_or(Stop::Untranslated(Site::Talk1))?,
    );
    if !game.state.force_custom_map {
        if game.state.campaign.cmpg_this_level == SWITCH_LEVEL {
            if first == TargetValue::Text(String::from(SWITCH_LINE)) {
                let mut nearest = -1.0;
                let mut least = f64::INFINITY;
                for (index, place) in game.world.regions.iter().enumerate() {
                    if place.use_on == SWITCH_REGION {
                        let local = crate::atom::slot(game.state.mp_myid)
                            .and_then(|at| game.world.mens.get(at))
                            .ok_or(Stop::Thrown(Site::Talk2))?;
                        let distance = crate::physics::dist2_d(
                            place.position_horizontal,
                            place.position_vertical,
                            local.position_horizontal,
                            local.position_vertical,
                        );
                        if distance < least {
                            least = distance;
                            nearest =
                                crate::atom::index_value(index).ok_or(Stop::Thrown(Site::Talk3))?;
                        }
                    }
                }
                if nearest < 0.0 {
                    return Err(Stop::Thrown(Site::Talk4));
                }
                game.events.push(Event::Trigger(TriggerEvent::RegionButton(
                    nearest, LIT_SWITCH,
                )));
            }
        }
    }
    Ok(())
}
