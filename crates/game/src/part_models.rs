//! The skin setter of a multiplayer character (`set_part_models`, the
//! setter of its `skin_snapshot`): a skin text another client sent, read
//! back into the character's palette, voice, character and part models,
//! after which the character's properties are set again and it spawns.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::map_load::character::{CharacterValue, PartModels, set_character_value};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::multiplayer::codec::PART_SEPARATOR;
use crate::multiplayer::{NetworkStop, StopKind};
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// The entries a palette needs; a shorter one is the text `----`.
const PALETTE_ENTRIES: usize = 4;

/// The sign of a custom part in the text.
const CUSTOM_SIGN: char = '-';

/// The prefix of a custom part's character value.
const CUSTOM_PART: &str = "c";

/// The character and the part models the text gives in order, after the
/// palette and the voice: `char`, `mdl_head`, the legs' upper, middle and
/// lower parts, the arms' upper and lower parts, `mdl_toe`, `mdl_body`.
const PARTS: usize = 14;

/// The key a JSON object gives `length` by.
const LENGTH_KEY: &str = "length";

/// Where the skin setter stopped: the exception a callee recorded (the
/// original throws there), else a callee that stopped.
fn stopped(state: &mut State) -> NetworkStop {
    match crate::thrown::catch(state) {
        Some(exception) => NetworkStop::new(StopKind::Throws, exception.site),
        None => NetworkStop::new(StopKind::Callee, Site::SetPartModels),
    }
}

/// A callee that found no value it needs.
const CALLEE: NetworkStop = NetworkStop::new(StopKind::Callee, Site::SetPartModels);

/// `snapshot.length===0`: an empty text or array, an object whose
/// `length` is 0. `null` and `undefined` have no properties: throws.
fn is_empty(snapshot: &SkinValue) -> Result<bool, NetworkStop> {
    match snapshot {
        SkinValue::Undefined | SkinValue::Null => {
            Err(NetworkStop::new(StopKind::Throws, Site::SetPartModels))
        }
        SkinValue::Boolean(_) | SkinValue::Number(_) => Ok(false),
        SkinValue::Text(text) => Ok(text.encode_utf16().next().is_none()),
        SkinValue::Array(elements) => Ok(elements.is_empty()),
        SkinValue::Object(entries) => Ok(entries.iter().any(|(key, value)| {
            key == LENGTH_KEY && matches!(value, SkinValue::Number(length) if *length == 0.0)
        })),
    }
}

/// `mc.set_part_models(snapshot, custom_check)` of character `index`: an
/// empty skin does nothing; one equal to the character's own
/// ([`crate::multiplayer::outgoing::skin_snapshot`]) neither. Else the
/// text, split at `~`, gives the palette (its code units; fewer than four
/// make it the text `----`), the voice's key and, in radix 36, the
/// character and each part model, a part `-<n>` the custom part `c<n>`.
/// The character's properties are set again
/// ([`crate::map_load::char_props::update_char_props`]) with its name
/// kept, it spawns ([`crate::spawn::spawn_player_immediately`]), takes
/// the palette and its colors, and the voice where the table has that key.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a skin of `null` or
/// `undefined`, one that is no text, a part missing from the text, the
/// character's own skin text) or a callee stops.
///
/// # Incomplete
/// A palette of fewer than four code units becomes the text `----`,
/// which [`crate::map_load::character::CharacterRecord::palette`] cannot
/// hold: it stops. So does a palette with a code unit outside the basic
/// plane.
pub(crate) fn set_part_models(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (index, snapshot): (usize, &SkinValue),
    custom_check: bool,
) -> Result<(), NetworkStop> {
    if is_empty(snapshot)? {
        return Ok(());
    }
    let own = crate::multiplayer::outgoing::skin_snapshot(
        world.mens.get(index).ok_or(CALLEE)?,
        level.characters.get(index).ok_or(CALLEE)?,
    )?;
    let SkinValue::Text(text) = snapshot else {
        return Err(NetworkStop::new(StopKind::Throws, Site::SetPartModelsSplit));
    };
    if own == *text {
        return Ok(());
    }
    let fields: Vec<&str> = text.split(PART_SEPARATOR).collect();
    let mut offset = 0;
    let palette_text = fields.get(offset).copied().unwrap_or_default();
    offset += 1;
    let is_basic = palette_text.chars().all(|unit| unit.len_utf16() == 1);
    let palette: Vec<String> = palette_text.chars().map(String::from).collect();
    if palette.len() < PALETTE_ENTRIES || !is_basic {
        return Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::SetPartModelsPalette,
        ));
    }
    let voice = fields.get(offset).copied();
    offset += 1;
    for part in 0..PARTS {
        let Some(field) = fields.get(offset).copied() else {
            return Err(NetworkStop::new(StopKind::Throws, Site::SetPartModelsPart));
        };
        offset += 1;
        let value = match field.strip_prefix(CUSTOM_SIGN) {
            Some(rest) => {
                let number = crate::script_text::parse_int_base36(rest);
                let mut custom = String::from(CUSTOM_PART);
                custom.push_str(&crate::number_text::number_to_string(number));
                CharacterValue::Text(custom)
            }
            None => CharacterValue::number(crate::script_text::parse_int_base36(field)),
        };
        set_part(world.mens.get_mut(index).ok_or(CALLEE)?, part, value);
    }
    let nickname = level.characters.get(index).ok_or(CALLEE)?.nickname.clone();
    let input = &state.main_timeline.load_input;
    let skin = crate::map_load::char_props::CharPropsInput {
        skin_model: [
            input.skin_model.first().cloned().unwrap_or_default(),
            input.skin_model.get(1).cloned().unwrap_or_default(),
        ],
    };
    let mut map_events = Vec::new();
    let updated = crate::map_load::char_props::update_char_props(
        state,
        world,
        level,
        index,
        custom_check,
        &skin,
        &mut map_events,
    );
    match updated {
        Ok(()) => events.push(Event::LoadMap(map_events)),
        Err(crate::map_load::LoadError::Thrown(site)) => {
            return Err(NetworkStop::new(StopKind::Throws, site));
        }
        Err(_) => return Err(CALLEE),
    }
    level.characters.get_mut(index).ok_or(CALLEE)?.nickname = nickname;
    let character = crate::atom::index_value(index).ok_or(CALLEE)?;
    crate::spawn::spawn_player_immediately(state, world, events, character)
        .ok_or_else(|| stopped(state))?;
    level.characters.get_mut(index).ok_or(CALLEE)?.palette = palette;
    events.push(Event::UpdatePlayerColorMp(character));
    let entry = voice.and_then(|key| {
        crate::map_load::voices::VOICES
            .iter()
            .find(|found| found.name == key)
    });
    if let Some(found) = entry {
        let player = world.mens.get_mut(index).ok_or(CALLEE)?;
        let record = level.characters.get_mut(index).ok_or(CALLEE)?;
        crate::map_load::voices::assign_voice(player, record, found.name).ok_or(CALLEE)?;
    }
    Ok(())
}

/// The part `part` of the text's order takes `value`: the character, then
/// the part models.
fn set_part(player: &mut crate::contact::Player, part: usize, value: CharacterValue) {
    if part == 0 {
        set_character_value(player, value);
        return;
    }
    let models: &mut PartModels = &mut player.models;
    let target = match part {
        1 => &mut models.head,
        2 => &mut models.leg1_upper,
        3 => &mut models.leg1_middle,
        4 => &mut models.leg1_lower,
        5 => &mut models.leg2_upper,
        6 => &mut models.leg2_middle,
        7 => &mut models.leg2_lower,
        8 => &mut models.arm1_upper,
        9 => &mut models.arm1_lower,
        10 => &mut models.arm2_upper,
        11 => &mut models.arm2_lower,
        12 => &mut models.toe,
        _ => &mut models.body,
    };
    *target = value;
}
