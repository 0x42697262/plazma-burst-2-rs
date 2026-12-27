//! Actions on a character's name, size and a gun's push, a decoration's
//! width and a door's surface link color.
use crate::character_scale::SMALLEST_SCALE;
use crate::contact::Event;
use crate::level_variables::{ScriptArray, VariableValue};
use crate::script_text::utf16_length;
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, parse_number, read, write};
use crate::trigger::variables::variable_at;
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;

/// The first unit of a color `TextField.is6DigitHexCode` accepts.
const COLOR_PREFIX: char = '#';

/// The length of a color `TextField.is6DigitHexCode` accepts.
const COLOR_LENGTH: usize = 7;

/// `target=""+target`, written back, then the text. A method stops at
/// `line`.
fn to_text_written(game: &mut Game, action: Action, line: Site) -> Result<String, Stop> {
    let value = read(game.level, action, Side::Second, line)?;
    let text = value.to_text().ok_or(Stop::Untranslated(line))?;
    write(
        game.level,
        action,
        Side::Second,
        TargetValue::Text(text.clone()),
        line,
    )?;
    Ok(text)
}

/// `TextField.is6DigitHexCode(text)`: `#` and six hexadecimal digits.
pub(crate) fn is_six_digit_hex_code(text: &str) -> bool {
    if !crate::script_text::starts_with_unit(text, COLOR_PREFIX) {
        return false;
    }
    if utf16_length(text) != COLOR_LENGTH {
        return false;
    }
    text.chars().skip(1).all(|unit| unit.is_ascii_hexdigit())
}

/// Case 52: character A is named B, unless it is a player in a match;
/// its label shows its name ([`TriggerEvent::NickLabel`]).
pub(crate) fn set_nickname(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetNickname1)?;
    let name = to_text_written(game, action, Site::SetNickname2)?;
    let at = first.slot();
    let may_rename = !game.state.mp_mode || {
        let character = at
            .and_then(|index| game.world.mens.get(index))
            .ok_or(Stop::Thrown(Site::SetNickname3))?;
        !character.isplayer
    };
    if may_rename {
        let record = at
            .and_then(|index| game.level.characters.get_mut(index))
            .ok_or(Stop::Thrown(Site::SetNickname4))?;
        record.nickname = name;
    }
    let record = at
        .and_then(|index| game.level.characters.get(index))
        .ok_or(Stop::Thrown(Site::SetNickname5))?;
    let shown = record.nickname.clone();
    game.events.push(Event::Trigger(TriggerEvent::NickLabel(
        first.to_number(),
        shown,
    )));
    Ok(())
}

/// Case 71: the surface link that follows door A shows color B where B
/// is a color `#rrggbb`: the first operation of its drawing takes it
/// ([`TriggerEvent::SurfaceLinkColor`]). `surface_color` and
/// `surface_index` are locals of the case.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparison and nested tests"
)]
pub(crate) fn color_surface_link(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::ColorSurfaceLink1)?;
    let color = to_text_written(game, action, Site::ColorSurfaceLink2)?;
    let mut found = None;
    let mut link = 0;
    while link < game.level.surf_lnk.len() {
        let follows = game.state.surf_lnk_to.get(link).copied();
        let is_followed = match (&first, follows) {
            (TargetValue::Number(door), Some(followed)) => followed == *door,
            (_, None)
            | (TargetValue::Undefined | TargetValue::Text(_) | TargetValue::Method, Some(_)) => {
                false
            }
        };
        if is_followed {
            found = Some(link);
            break;
        }
        link += 1;
    }
    if let Some(link) = found {
        if is_six_digit_hex_code(&color) {
            let index = crate::atom::index_value(link)
                .ok_or(Stop::Untranslated(Site::ColorSurfaceLink3))?;
            game.events
                .push(Event::Trigger(TriggerEvent::SurfaceLinkColor(index, color)));
        }
    }
    Ok(())
}

/// Case 218: gun A's projectiles push B times as hard. The gun goes to
/// the global `mcc`.
pub(crate) fn set_knockback(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetKnockback1)?;
    let push = parse_number(game.level, action, Side::Second, Site::SetKnockback2)?;
    crate::trigger::gun_moves::hold_in_mcc(game, &first);
    first
        .slot()
        .and_then(|at| game.world.guns.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetKnockback3))?
        .knockback_multiplier = crate::level_variables::VariableValue::Number(push);
    Ok(())
}

/// Case 220: character A takes scale B (`set_player_scale`). A character
/// that does not exist throws in it, unless a multiplayer app leaves it
/// first.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn set_scale(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetScale1)?;
    let scale = parse_number(game.level, action, Side::Second, Site::SetScale2)?;
    let at = first
        .slot()
        .filter(|index| game.world.mens.get(*index).is_some());
    if let Some(index) = at {
        crate::character_scale::set_player_scale(
            game.state,
            game.world,
            game.level,
            game.events,
            index,
            scale,
        )
        .ok_or(Stop::Untranslated(Site::SetScale3))?;
    } else {
        if game.state.mp_mode {
            if game.state.mp_app {
                return Ok(());
            }
        }
        return Err(Stop::Thrown(Site::SetScale3));
    }
    Ok(())
}

/// The text case 90 turns a color's `#` into before it reads the color.
const COLOR_PREFIXES: (&str, &str) = ("#", "0x");

/// The masks and shifts of a color's red, green and blue bytes.
const COLOR_BYTES: [(i32, u32); 3] = [(0x00FF_0000, 16), (0x0000_FF00, 8), (0x0000_00FF, 0)];

/// The largest byte, which a blood color's channel is a share of.
const BYTE_MAX: f64 = 255.0;

/// The blood color channels' scale.
const BLOOD_SCALE: f64 = 2.0;

/// Case 90: character A bleeds the color B, `""+B` written back: its
/// first `#` becomes `0x` and the text is read by `parse_integer`, a
/// decimal `parseInt` (so `#ff0000` and `0xff0000` read as 0, and 0
/// where it reads no digits); each byte of the number, an int32, gives
/// a channel `byte/255*2`. The bytes are `var` locals of the runner. A
/// character that does not exist throws.
pub(crate) fn set_blood_color(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetBloodColor1)?;
    let text = to_text_written(game, action, Site::SetBloodColor2)?;
    let (hash, hexadecimal) = COLOR_PREFIXES;
    let parsed = TargetValue::Text(text.replacen(hash, hexadecimal, 1)).parse_integer();
    let color = pb2_js_number::to_int32(parsed.to_number());
    let [red, green, blue] = COLOR_BYTES.map(|(mask, shift)| f64::from((color & mask) >> shift));
    let target = first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetBloodColor3))?;
    target.blood_red = red / BYTE_MAX * BLOOD_SCALE;
    target.blood_green = green / BYTE_MAX * BLOOD_SCALE;
    target.blood_blue = blue / BYTE_MAX * BLOOD_SCALE;
    Ok(())
}

/// The number `set_player_scale` goes on with for the variable value
/// `value`: a number as it is, 0.001 for any other value below 0.001
/// (`scale<0.001`, `ToNumber` of its text); `None` for any other value,
/// which it would keep as the character's `scale`.
fn held_scale(value: &VariableValue, arrays: &[ScriptArray]) -> Option<f64> {
    if let VariableValue::Number(number) = value {
        return Some(*number);
    }
    if value.to_number(arrays) < SMALLEST_SCALE {
        return Some(SMALLEST_SCALE);
    }
    None
}

/// Case 221: character A takes the scale variable B holds
/// (`set_player_scale`, as case 220). A value that is not a number and
/// not below 0.001 would be stored as the character's `scale`, which
/// holds only numbers here, and stops; before it a multiplayer app
/// leaves, and a character that does not exist throws where its scale is
/// read.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn set_scale_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetScaleFromVariable1)?;
    let value = variable_at(game, action, Side::Second, Site::SetScaleFromVariable2)?;
    let at = first
        .slot()
        .filter(|index| game.world.mens.get(*index).is_some());
    let Some(scale) = held_scale(&value, &game.state.level_variables.arrays) else {
        if game.state.mp_mode {
            if game.state.mp_app {
                return Ok(());
            }
        }
        if at.is_none() {
            return Err(Stop::Thrown(Site::SetScaleFromVariable3));
        }
        return Err(Stop::Untranslated(Site::SetScaleFromVariable3));
    };
    if let Some(index) = at {
        crate::character_scale::set_player_scale(
            game.state,
            game.world,
            game.level,
            game.events,
            index,
            scale,
        )
        .ok_or(Stop::Untranslated(Site::SetScaleFromVariable3))?;
    } else {
        if game.state.mp_mode {
            if game.state.mp_app {
                return Ok(());
            }
        }
        return Err(Stop::Thrown(Site::SetScaleFromVariable3));
    }
    Ok(())
}

/// Case 267: decoration A is stretched to `parseFloat(B)` across, then
/// its `on_move` runs. A is converted and not written back.
pub(crate) fn set_decor_width(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::SetDecorWidth1)?
        .parse_integer()
        .to_number();
    let width = read(game.level, action, Side::Second, Site::SetDecorWidth2)?.parse_float();
    crate::trigger::decor_looks::stretch(game, index, width)
}

/// Case 268: decoration A is stretched to `parseFloat(B)` down, then its
/// `on_move` runs. A is converted and not written back.
pub(crate) fn set_decor_height(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::SetDecorHeight1)?
        .parse_integer()
        .to_number();
    let height = read(game.level, action, Side::Second, Site::SetDecorHeight2)?.parse_float();
    crate::trigger::decor_looks::heighten(game, index, height)
}

/// Case 533: the character variable A names, floored, takes the scale
/// `Number` of variable B, which the runner's script redefines as
/// `parseFloat`, as case 220 gives one (`set_player_scale`). A and B are
/// the values the runner read before the `switch`. A character that does
/// not exist throws where its scale is read, unless a multiplayer app
/// leaves first.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn set_scale_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, first, Site::SetScaleByVariables1)?
            .to_number(arrays),
    );
    let arrays = &game.state.level_variables.arrays;
    let scale = crate::trigger::variables::variable_of(game, second, Site::SetScaleByVariables2)?
        .parse_float(arrays);
    let at = crate::atom::slot(index).filter(|at| game.world.mens.get(*at).is_some());
    let Some(at) = at else {
        if game.state.mp_mode {
            if game.state.mp_app {
                return Ok(());
            }
        }
        return Err(Stop::Thrown(Site::SetScaleByVariables3));
    };
    crate::character_scale::set_player_scale(
        game.state,
        game.world,
        game.level,
        game.events,
        at,
        scale,
    )
    .ok_or(Stop::Untranslated(Site::SetScaleByVariables3))
}

/// Case 523: the character variable A names, floored, bleeds the color B:
/// `String(B)` with every `#` made `0x` (`split`, `join`), read by
/// `parse_integer`'s decimal `parseInt`, each byte giving a channel
/// `byte/255*2` as in case 90. A and B are the values the runner read
/// before the `switch`; `color_value`, `red`, `green` and `blue` are its
/// `var` locals. A character that does not exist throws.
pub(crate) fn set_blood_color_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let value =
        crate::trigger::variables::variable_of(game, first, Site::SetBloodColorByVariable1)?;
    let index = pb2_js_number::js_floor(value.to_number(&game.state.level_variables.arrays));
    let text = second
        .to_text()
        .ok_or(Stop::Untranslated(Site::SetBloodColorByVariable2))?;
    let (hash, hexadecimal) = COLOR_PREFIXES;
    let parsed = TargetValue::Text(text.replace(hash, hexadecimal)).parse_integer();
    let color = pb2_js_number::to_int32(parsed.to_number());
    let [red, green, blue] = COLOR_BYTES.map(|(mask, shift)| f64::from((color & mask) >> shift));
    let target = crate::atom::slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetBloodColorByVariable3))?;
    target.blood_red = red / BYTE_MAX * BLOOD_SCALE;
    target.blood_green = green / BYTE_MAX * BLOOD_SCALE;
    target.blood_blue = blue / BYTE_MAX * BLOOD_SCALE;
    Ok(())
}

/// Where cases 446 to 449 read the character and the opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GuiSource {
    /// Case 446: character `Math.floor(A)`, opacity `Number(B)`.
    Targets,
    /// Case 447: character `Math.floor(A)`, opacity `Number` of variable B.
    VariableOpacity,
    /// Case 448: character `Math.floor` of variable A, opacity `Number(B)`.
    VariableCharacter,
    /// Case 449: both from variables.
    Variables,
}

/// Cases 446 to 449: the `gui` (label and bars) of a character takes an
/// opacity, `Number` being the runner's `parseFloat`
/// ([`TriggerEvent::GuiAlpha`]). The character is read first; one that
/// does not exist throws before the opacity is read.
pub(crate) fn set_gui_alpha(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    source: GuiSource,
) -> Result<(), Stop> {
    let line = match source {
        GuiSource::Targets => Site::SetGuiAlpha1,
        GuiSource::VariableOpacity => Site::SetGuiAlpha2,
        GuiSource::VariableCharacter => Site::SetGuiAlpha3,
        GuiSource::Variables => Site::SetGuiAlpha4,
    };
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let character = match source {
        GuiSource::Targets | GuiSource::VariableOpacity => first.to_number(),
        GuiSource::VariableCharacter | GuiSource::Variables => {
            crate::trigger::variables::variable_of(game, first, line)?.to_number(arrays)
        }
    };
    let index = pb2_js_number::js_floor(character);
    crate::atom::slot(index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(line))?;
    let alpha = match source {
        GuiSource::Targets | GuiSource::VariableCharacter => second.parse_float(),
        GuiSource::VariableOpacity | GuiSource::Variables => {
            crate::trigger::variables::variable_of(game, second, line)?.parse_float(arrays)
        }
    };
    game.events
        .push(Event::Trigger(TriggerEvent::GuiAlpha(index, alpha)));
    Ok(())
}

/// Case 346: the label (`gui.txt1`) of character `Math.floor(A)` shows
/// where B, the value the runner read before the `switch`, loosely equals
/// the text `true` ([`TriggerEvent::NickLabelShown`]). A character that
/// does not exist throws.
pub(crate) fn show_label(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(first.to_number());
    crate::atom::slot(index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::ShowLabel))?;
    let shown = second.loosely_equals_text(TRUE_TEXT);
    game.events
        .push(Event::Trigger(TriggerEvent::NickLabelShown(index, shown)));
    Ok(())
}

/// The text case 346 compares B with.
const TRUE_TEXT: &str = "true";
