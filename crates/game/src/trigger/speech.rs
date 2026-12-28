//! The text to speech actions: a level variable takes a voice, a plain
//! object of `pitch`, `volume`, `voice` and `rate`; the actions set its
//! parts and speak a text with it. Speaking traces the call it would make
//! (debug output), as the page's `ExternalInterface` has no `available`
//! and so never calls the speech of the page; preparing calls nothing for
//! the same reason.
use crate::level_variables::{
    Inherited, PlainObject, VariableValue, store_object_property, write_variable,
};
use crate::number_text::number_to_string;
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::variables::{name_of, variable};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;
use alloc::vec::Vec;

/// The name of the voice's part that names the voice, `voice`.
const VOICE_KEY: &str = "voice";

/// The voice a new voice object names.
const DEFAULT_VOICE: &str = "English";

/// The pitch, volume and rate of a new voice object.
const DEFAULT_PART: f64 = 1.0;

/// The start of the traced speech call, `TTS_Speak( "`.
const SPEAK_START: &str = "TTS_Speak( \"";

/// Between the text and the voice's name, `", "`.
const TEXT_END: &str = "\", \"";

/// After the voice's name, `", `.
const VOICE_END: &str = "\", ";

/// Between the numbers, `, `.
const NUMBER_SEPARATOR: &str = ", ";

/// The end of the traced speech call, ` )`.
const SPEAK_END: &str = " )";

/// A backslash, which the call's text doubles.
const BACKSLASH: &str = "\\";

/// A doubled backslash.
const DOUBLE_BACKSLASH: &str = "\\\\";

/// A quote, which the call's text puts a backslash before.
const QUOTE: &str = "\"";

/// A quote after a backslash.
const ESCAPED_QUOTE: &str = "\\\"";

/// A part of a voice that cases 199, 200 and 244 set: its name and the
/// bounds `Math.max(Math.min(B,highest),lowest)` keeps B within.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VoicePart {
    /// The property name.
    name: &'static str,
    /// The highest value.
    highest: f64,
    /// The lowest value.
    lowest: f64,
}

/// Case 199: `volume`, from 0 to 1.5.
pub(crate) const VOLUME: VoicePart = VoicePart {
    name: "volume",
    highest: 1.5,
    lowest: 0.0,
};

/// Case 200: `pitch`, from 0 to 1.5.
pub(crate) const PITCH: VoicePart = VoicePart {
    name: "pitch",
    highest: 1.5,
    lowest: 0.0,
};

/// Case 244: `rate`, from 0.1 to 3.
pub(crate) const RATE: VoicePart = VoicePart {
    name: "rate",
    highest: 3.0,
    lowest: 0.1,
};

/// Case 198: variable A takes a new voice,
/// `{pitch:1,volume:1,voice:"English",rate:1}`. A is read from the
/// trigger again; its `try` then tests `ExternalInterface.available`,
/// which the page does not define, so nothing is prepared.
pub(crate) fn make_voice(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::MakeVoice)?;
    let name = name_of(&first, Site::MakeVoice)?;
    let entries = Vec::from([
        (
            String::from(PITCH.name),
            VariableValue::Number(DEFAULT_PART),
        ),
        (
            String::from(VOLUME.name),
            VariableValue::Number(DEFAULT_PART),
        ),
        (
            String::from(VOICE_KEY),
            VariableValue::Text(String::from(DEFAULT_VOICE)),
        ),
        (String::from(RATE.name), VariableValue::Number(DEFAULT_PART)),
    ]);
    let object = PlainObject::literal(&mut game.state.variable_store_caches, entries);
    let id = game.state.level_variables.new_object(object);
    write_variable(game.state, Site::MakeVoice, name, VariableValue::Object(id));
    Ok(())
}

/// `holder[name]=value` for the value variable A holds: a plain object,
/// an array or a method of `Object.prototype` takes the property (the
/// method for the page, [`LevelVariables::method_properties`]); a number
/// or a text, whose wrapper takes it and is dropped, nothing (the runner
/// is not strict code); `undefined` throws at `line`.
///
/// # Incomplete
/// `Object.prototype` itself (`level_variables["__proto__"]`) would take
/// the property as one every object of the page then inherits and every
/// `for in` of the game visits: it stops.
///
/// [`LevelVariables::method_properties`]: crate::level_variables::LevelVariables::method_properties
fn set_part(
    game: &mut Game,
    holder: &VariableValue,
    (name, value): (&str, VariableValue),
    line: Site,
) -> Result<(), Stop> {
    match holder {
        VariableValue::Undefined => Err(Stop::Thrown(line)),
        VariableValue::Number(_) | VariableValue::Text(_) => Ok(()),
        VariableValue::Array(id) => {
            let array = game
                .state
                .level_variables
                .arrays
                .get_mut(id.0)
                .ok_or(Stop::Untranslated(line))?;
            if let Some(found) = array
                .named
                .iter_mut()
                .find(|(property, _)| property == name)
            {
                found.1 = value;
            } else {
                array.named.push((String::from(name), value));
            }
            Ok(())
        }
        VariableValue::Object(id) => {
            let object = game
                .state
                .level_variables
                .objects
                .get_mut(id.0)
                .ok_or(Stop::Untranslated(line))?;
            store_object_property(
                &mut game.state.variable_store_caches,
                object,
                (line, String::from(name)),
                value,
            );
            Ok(())
        }
        VariableValue::Inherited(Inherited::Method(method)) => {
            let properties = &mut game.state.level_variables.method_properties;
            if let Some(found) = properties
                .iter_mut()
                .find(|(owner, property, _)| owner == method && property == name)
            {
                found.2 = value;
            } else {
                properties.push((method, String::from(name), value));
            }
            Ok(())
        }
        VariableValue::Inherited(Inherited::Prototype) => Err(Stop::Untranslated(line)),
    }
}

/// `holder[name]` for the value a variable holds: an own property of a
/// plain object, or a property an action gave an array or a method of
/// `Object.prototype`, else `undefined` (a number's or a text's wrapper,
/// a function and `Object.prototype` have none of these names);
/// `undefined` throws at `line`.
fn part(
    game: &Game,
    holder: &VariableValue,
    name: &str,
    line: Site,
) -> Result<VariableValue, Stop> {
    match holder {
        VariableValue::Undefined => Err(Stop::Thrown(line)),
        VariableValue::Number(_)
        | VariableValue::Text(_)
        | VariableValue::Inherited(Inherited::Prototype) => Ok(VariableValue::Undefined),
        VariableValue::Array(id) => Ok(game
            .state
            .level_variables
            .arrays
            .get(id.0)
            .and_then(|array| {
                array
                    .named
                    .iter()
                    .find(|(property, _)| property == name)
                    .map(|(_, value)| value.clone())
            })
            .unwrap_or_default()),
        VariableValue::Object(id) => game
            .state
            .level_variables
            .objects
            .get(id.0)
            .ok_or(Stop::Untranslated(line))?
            .get(name, &game.state.level_variables)
            .ok_or(Stop::Untranslated(line)),
        VariableValue::Inherited(Inherited::Method(method)) => Ok(game
            .state
            .level_variables
            .method_properties
            .iter()
            .find(|(owner, property, _)| owner == method && property == name)
            .map(|(_, _, value)| value.clone())
            .unwrap_or_default()),
    }
}

/// Cases 199, 200 and 244: the part `part` of the voice variable A holds
/// becomes `Math.max(Math.min(B,highest),lowest)`, B read from the
/// trigger again as a number.
pub(crate) fn set_voice_part(
    game: &mut Game,
    action: Action,
    voice_part: VoicePart,
    line: Site,
) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, line)?;
    let name = name_of(&first, line)?;
    let holder = variable(game, &name, line)?;
    let second = read(game.level, action, Side::Second, line)?;
    let bounded = crate::contact::js_max(
        crate::contact::js_min(second.to_number(), voice_part.highest),
        voice_part.lowest,
    );
    set_part(
        game,
        &holder,
        (voice_part.name, VariableValue::Number(bounded)),
        line,
    )
}

/// Case 201: the voice variable A holds names the voice B, read from the
/// trigger again as it is. A method, which no variable value holds, stops.
pub(crate) fn set_voice_name(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetVoiceName)?;
    let name = name_of(&first, Site::SetVoiceName)?;
    let holder = variable(game, &name, Site::SetVoiceName)?;
    let second = read(game.level, action, Side::Second, Site::SetVoiceName)?;
    let value = match second {
        TargetValue::Undefined => VariableValue::Undefined,
        TargetValue::Number(number) => VariableValue::Number(number),
        TargetValue::Text(text) => VariableValue::Text(text),
        TargetValue::Method => return Err(Stop::Untranslated(Site::SetVoiceName)),
    };
    set_part(game, &holder, (VOICE_KEY, value), Site::SetVoiceName)
}

/// `text.split("\\").join("\\\\").split("\"").join("\\\"")`.
fn escaped(text: &str) -> String {
    text.replace(BACKSLASH, DOUBLE_BACKSLASH)
        .replace(QUOTE, ESCAPED_QUOTE)
}

/// The text a value of the speech call must be to `split`: a text; any
/// other value has no `split` and throws at `line`.
fn text_to_split(value: &VariableValue, line: Site) -> Result<String, Stop> {
    match value {
        VariableValue::Text(text) => Ok(text.clone()),
        VariableValue::Undefined
        | VariableValue::Number(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => Err(Stop::Thrown(line)),
    }
}

/// Cases 202 and 203: `trace` the speech call of `said`, whose text must
/// be a text, with the voice variable A holds: its `voice` (a text), then
/// `pitch`, `volume*fx_volume` and `rate`, in that order of reads. The
/// `try` after it tests `ExternalInterface.available`, which the page does
/// not define, so nothing is spoken.
fn speak(game: &mut Game, action: Action, said: &VariableValue, line: Site) -> Result<(), Stop> {
    let text = escaped(&text_to_split(said, line)?);
    let first = read(game.level, action, Side::First, line)?;
    let name = name_of(&first, line)?;
    let holder = variable(game, &name, line)?;
    let voice = escaped(&text_to_split(
        &part(game, &holder, VOICE_KEY, line)?,
        line,
    )?);
    let arrays = &game.state.level_variables.arrays;
    let pitch = part(game, &holder, PITCH.name, line)?.to_text(arrays);
    let volume =
        part(game, &holder, VOLUME.name, line)?.to_number(arrays) * game.state.sound_mix.fx_volume;
    let rate = part(game, &holder, RATE.name, line)?.to_text(arrays);
    let mut call = String::from(SPEAK_START);
    for piece in [
        text.as_str(),
        TEXT_END,
        voice.as_str(),
        VOICE_END,
        pitch.as_str(),
        NUMBER_SEPARATOR,
        number_to_string(volume).as_str(),
        NUMBER_SEPARATOR,
        rate.as_str(),
        SPEAK_END,
    ] {
        call.push_str(piece);
    }
    game.events
        .push(crate::contact::Event::Trigger(TriggerEvent::TraceText(
            call,
        )));
    Ok(())
}

/// Case 202: speak the text B, read from the trigger again, with the voice
/// variable A holds ([`speak`]). A B that is no text throws.
pub(crate) fn speak_text(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, Site::SpeakText)?;
    let said = match second {
        TargetValue::Text(text) => VariableValue::Text(text),
        TargetValue::Undefined | TargetValue::Number(_) | TargetValue::Method => {
            return Err(Stop::Thrown(Site::SpeakText));
        }
    };
    speak(game, action, &said, Site::SpeakText)
}

/// Case 203: speak the text variable B holds with the voice variable A
/// holds ([`speak`]). A value that is no text throws.
pub(crate) fn speak_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, Site::SpeakVariable)?;
    let name = name_of(&second, Site::SpeakVariable)?;
    let said = variable(game, &name, Site::SpeakVariable)?;
    speak(game, action, &said, Site::SpeakVariable)
}
