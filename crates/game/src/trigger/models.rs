//! Actions that change how a character looks and how it can be handled:
//! its character number, its part models, whether it can be hit or drop
//! its guns, and its stability.
use crate::contact::{Event, Player};
use crate::map_load::character::{
    CharacterValue, PartModels, character_value, set_character_value,
};
use crate::map_load::second_pass::{CharacterNumber, int_of_text};
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, read, write};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;
use pb2_js_number::js_floor;

/// The palette text that leaves a part its own colors,
/// `no_color`.
const NO_COLOR: &str = "-";

/// The palette text case 347 gives every entry, `dash_color`, the same
/// `-` as [`NO_COLOR`] under another name.
const DASH_COLOR: &str = "-";

/// The entries of `palette` an action sets, `palette[0]` to `palette[3]`.
const PALETTE_ENTRIES: usize = 4;

/// `int(v)` of a target: `undefined` and a method have no `charAt` and
/// throw at `line`.
fn int(value: &TargetValue, line: Site) -> Result<CharacterValue, Stop> {
    let text = match value {
        TargetValue::Number(number) => crate::number_text::number_to_string(*number),
        TargetValue::Text(text) => text.clone(),
        TargetValue::Undefined | TargetValue::Method => return Err(Stop::Thrown(line)),
    };
    match int_of_text(&text) {
        CharacterNumber::Number(number) => Ok(CharacterValue::number(number)),
        CharacterNumber::Custom(text) => Ok(CharacterValue::Text(text)),
    }
}

/// `mens[v]`; one that does not exist throws at `line`, where its first
/// property is written.
fn character_mut<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: Site,
) -> Result<&'world mut Player, Stop> {
    value
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `spawn_player_immediately(mens[v])`, which `None` from the translated
/// function stops at `line`.
fn spawn(game: &mut Game, value: &TargetValue, line: Site) -> Result<(), Stop> {
    crate::spawn::spawn_player_immediately(game.state, game.world, game.events, value.to_number())
        .ok_or(Stop::Untranslated(line))
}

/// `update_char_props(mens[at])`, its display requests sent as one
/// [`Event::LoadMap`]; a failure stops at `line`.
fn update_char_props(game: &mut Game, at: usize, line: Site) -> Result<(), Stop> {
    let input = &game.state.main_timeline.load_input;
    let skin = crate::map_load::char_props::CharPropsInput {
        skin_model: [
            input.skin_model.first().cloned().unwrap_or_default(),
            input.skin_model.get(1).cloned().unwrap_or_default(),
        ],
    };
    let mut map_events = alloc::vec::Vec::new();
    crate::map_load::char_props::update_char_props(
        game.state,
        game.world,
        game.level,
        at,
        false,
        &skin,
        &mut map_events,
    )
    .map_err(|_| Stop::Untranslated(line))?;
    game.events.push(Event::LoadMap(map_events));
    Ok(())
}

/// Case 58: character A becomes character number B, `int(B)`: its
/// palette is cleared, every part takes the number, it shows, its
/// properties are set again and it spawns at once, keeping the pause
/// before its next shot. `B` and `previous_model` are locals of the
/// case.
pub(crate) fn set_character(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetCharacter1)?;
    let second = read(game.level, action, Side::Second, Site::SetCharacter2)?;
    let model = int(&second, Site::SetCharacter2)?;
    let at = first.slot().ok_or(Stop::Thrown(Site::SetCharacter3))?;
    game.world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::SetCharacter3))?;
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(Site::SetCharacter3))?;
    for entry in (0..PALETTE_ENTRIES).rev() {
        *record
            .palette
            .get_mut(entry)
            .ok_or(Stop::Untranslated(Site::SetCharacter3))? = String::from(NO_COLOR);
    }
    let character = character_mut(game, &first, Site::SetCharacter4)?;
    set_character_value(character, model);
    character.models = PartModels::all(&character_value(character));
    character.alpha = 1.0;
    let wep_pause = character.wep_pause;
    update_char_props(game, at, Site::SetCharacter5)?;
    spawn(game, &first, Site::SetCharacter6)?;
    character_mut(game, &first, Site::SetCharacter7)?.wep_pause = wep_pause;
    Ok(())
}

/// Case 347: the character variable A names, floored, becomes character
/// number `Math.floor` of variable B, as case 58 makes one (palette
/// cleared, every part the number, shown, its properties set again and
/// spawned at once), without keeping the pause before its next shot. The
/// character goes into `mc`, the runner's `var` local; a character that
/// does not exist throws at its palette. A and B are the values the
/// runner read before the `switch`.
pub(crate) fn set_character_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = js_floor(
        crate::trigger::variables::variable_of(game, first, Site::SetCharacterByVariables1)?
            .to_number(arrays),
    );
    *mc = crate::trigger::RunnerClip::character(game.world, crate::atom::slot(index));
    let at = crate::atom::slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::SetCharacterByVariables2))?;
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(Site::SetCharacterByVariables2))?;
    for entry in (0..PALETTE_ENTRIES).rev() {
        *record
            .palette
            .get_mut(entry)
            .ok_or(Stop::Untranslated(Site::SetCharacterByVariables2))? = String::from(DASH_COLOR);
    }
    let arrays = &game.state.level_variables.arrays;
    let model = js_floor(
        crate::trigger::variables::variable_of(game, second, Site::SetCharacterByVariables3)?
            .to_number(arrays),
    );
    let character = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::SetCharacterByVariables3))?;
    set_character_value(character, CharacterValue::number(model));
    character.models = PartModels::all(&character_value(character));
    character.alpha = 1.0;
    update_char_props(game, at, Site::SetCharacterByVariables4)?;
    crate::spawn::spawn_player_immediately(game.state, game.world, game.events, index)
        .ok_or(Stop::Untranslated(Site::SetCharacterByVariables5))
}

/// `triggers[a].actions_target_a[action_index]=Math.floor(...)`, then the
/// value.
fn floor_first(game: &mut Game, action: Action, line: Site) -> Result<TargetValue, Stop> {
    let value = read(game.level, action, Side::First, line)?;
    let floored = TargetValue::Number(js_floor(value.to_number()));
    write(game.level, action, Side::First, floored.clone(), line)?;
    Ok(floored)
}

/// Case 168: character A's palette takes the first four UTF-16 code
/// units of B's text (`charAt`, an empty text past its end), and its
/// part clips the colors ([`TriggerEvent::PlayerColors`]). A is floored
/// in place (a uid gives NaN); a character that does not exist throws.
/// `mc` and `palette` are `var` locals of the runner.
///
/// # Quirk
/// A lone surrogate cannot be held by a Rust [`String`] and becomes
/// U+FFFD.
pub(crate) fn set_palette(
    game: &mut Game,
    action: Action,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let first = floor_first(game, action, Site::SetPalette1)?;
    *mc = crate::trigger::RunnerClip::character(game.world, first.slot());
    let second = read(game.level, action, Side::Second, Site::SetPalette2)?;
    let text = second
        .to_text()
        .ok_or(Stop::Untranslated(Site::SetPalette2))?;
    let at = first.slot().ok_or(Stop::Thrown(Site::SetPalette3))?;
    game.world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::SetPalette3))?;
    let units: alloc::vec::Vec<u16> = text.encode_utf16().collect();
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(Site::SetPalette3))?;
    for entry in 0..PALETTE_ENTRIES {
        let character = units
            .get(entry)
            .map(|unit| String::from_utf16_lossy(&[*unit]))
            .unwrap_or_default();
        *record
            .palette
            .get_mut(entry)
            .ok_or(Stop::Untranslated(Site::SetPalette3))? = character;
    }
    game.events.push(Event::Trigger(TriggerEvent::PlayerColors(
        first.to_number(),
    )));
    Ok(())
}

/// Case 290: A becomes `Math.floor(A)`, written back; character A, the
/// case's `let` local `mc`, takes the first four UTF-16 code units of
/// variable B's text (the runner's `var` local `palette`) as its
/// palette, and its part clips the colors
/// ([`TriggerEvent::PlayerColors`]). A character that does not exist
/// throws.
///
/// # Quirk
/// A lone surrogate cannot be held by a Rust [`String`] and becomes
/// U+FFFD.
pub(crate) fn set_palette_floored(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index =
        js_floor(read(game.level, action, Side::First, Site::SetPaletteFloored1)?.to_number());
    write(
        game.level,
        action,
        Side::First,
        TargetValue::Number(index),
        Site::SetPaletteFloored1,
    )?;
    let text = crate::trigger::variables::variable_at(
        game,
        action,
        Side::Second,
        Site::SetPaletteFloored2,
    )?
    .to_text(&game.state.level_variables.arrays);
    let at = crate::atom::slot(index).ok_or(Stop::Thrown(Site::SetPaletteFloored3))?;
    game.world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::SetPaletteFloored3))?;
    let units: alloc::vec::Vec<u16> = text.encode_utf16().collect();
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(Site::SetPaletteFloored3))?;
    for entry in 0..PALETTE_ENTRIES {
        let character = units
            .get(entry)
            .map(|unit| String::from_utf16_lossy(&[*unit]))
            .unwrap_or_default();
        *record
            .palette
            .get_mut(entry)
            .ok_or(Stop::Untranslated(Site::SetPaletteFloored3))? = character;
    }
    game.events
        .push(Event::Trigger(TriggerEvent::PlayerColors(index)));
    Ok(())
}

/// Case 359: the character variable A names, floored, takes the first four
/// UTF-16 code units of variable B's text as its palette, as case 168 does,
/// and its part clips the colors ([`TriggerEvent::PlayerColors`]). A and B
/// are the values the runner read before the `switch`; `mc` and `palette`
/// are the runner's `var` locals. A character that does not exist throws.
///
/// # Quirk
/// A lone surrogate cannot be held by a Rust [`String`] and becomes
/// U+FFFD.
pub(crate) fn set_palette_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = js_floor(
        crate::trigger::variables::variable_of(game, first, Site::SetPaletteByVariables1)?
            .to_number(arrays),
    );
    *mc = crate::trigger::RunnerClip::character(game.world, crate::atom::slot(index));
    let text = crate::trigger::variables::variable_of(game, second, Site::SetPaletteByVariables2)?
        .to_text(arrays);
    let at = crate::atom::slot(index).ok_or(Stop::Thrown(Site::SetPaletteByVariables3))?;
    game.world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::SetPaletteByVariables3))?;
    let units: alloc::vec::Vec<u16> = text.encode_utf16().collect();
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(Site::SetPaletteByVariables3))?;
    for entry in 0..PALETTE_ENTRIES {
        let character = units
            .get(entry)
            .map(|unit| String::from_utf16_lossy(&[*unit]))
            .unwrap_or_default();
        *record
            .palette
            .get_mut(entry)
            .ok_or(Stop::Untranslated(Site::SetPaletteByVariables3))? = character;
    }
    game.events
        .push(Event::Trigger(TriggerEvent::PlayerColors(index)));
    Ok(())
}

/// Case 88: character A moves with mobility `parseFloat(B)`; both are
/// converted and written back, and a character that does not exist
/// throws.
pub(crate) fn set_mobility(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetMobility1)?;
    let mobility =
        crate::trigger::target::parse_number(game.level, action, Side::Second, Site::SetMobility2)?;
    character_mut(game, &first, Site::SetMobility3)?.mobility = mobility;
    Ok(())
}

/// Case 89: character A's armor `armored` becomes `parse_integer(B)`;
/// both are converted and written back. A value that is not a number,
/// which the field cannot hold, stops; a character that does not exist
/// throws.
pub(crate) fn set_armor(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetArmor1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetArmor2)?;
    character_mut(game, &first, Site::SetArmor3)?;
    let armor = second.to_held_number(Site::SetArmor3)?;
    character_mut(game, &first, Site::SetArmor3)?.armored = armor;
    Ok(())
}

/// Case 297: character A jumps `parseFloat(B)` times as high
/// (`jump_scale`); both are converted and written back, and a character
/// that does not exist throws.
pub(crate) fn set_jump_scale(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetJumpScale1)?;
    let scale = crate::trigger::target::parse_number(
        game.level,
        action,
        Side::Second,
        Site::SetJumpScale2,
    )?;
    character_mut(game, &first, Site::SetJumpScale3)?.jump_scale = scale;
    Ok(())
}

/// The opacity case 274 gives a character it makes solid again.
const SOLID: f64 = 1.0;

/// Cases 273 and 274: character A becomes a ghost (`is_ghost`), or
/// solid again at full opacity. A is converted and written back; a
/// character that does not exist throws.
pub(crate) fn set_ghost(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let lines = if case == GHOST {
        (Site::SetGhost1, Site::SetGhost2)
    } else {
        (Site::SetGhost3, Site::SetGhost4)
    };
    let first = parse_integer(game.level, action, Side::First, lines.0)?;
    let target = character_mut(game, &first, lines.1)?;
    if case == GHOST {
        target.is_ghost = true;
    } else {
        target.is_ghost = false;
        target.alpha = SOLID;
    }
    Ok(())
}

/// The case that makes a ghost; 274 makes a character solid.
const GHOST: u32 = 273;

/// The voice a character takes in case 272 where `voices` has no own
/// key B, `voices.mute`.
const MUTE_VOICE: &str = "mute";

/// Case 272: character A speaks with voice B where `voices` has B as an
/// own key (`hasOwnProperty`, the 22 voices of), else with `mute`. B is
/// written back as it is; a method's source text names no voice. A
/// character that does not exist throws at the write.
pub(crate) fn set_voice(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetVoice1)?;
    let second = read(game.level, action, Side::Second, Site::SetVoice2)?;
    write(
        game.level,
        action,
        Side::Second,
        second.clone(),
        Site::SetVoice2,
    )?;
    let own = second
        .to_text()
        .and_then(|key| crate::map_load::voices::voice(&key));
    let (entry, line) = match own {
        Some(entry) => (entry, Site::SetVoice3),
        None => (
            crate::map_load::voices::voice(MUTE_VOICE)
                .ok_or(Stop::Untranslated(Site::SetVoice4))?,
            Site::SetVoice4,
        ),
    };
    let at = first
        .slot()
        .filter(|index| game.world.mens.get(*index).is_some())
        .ok_or(Stop::Thrown(line))?;
    let player = game.world.mens.get_mut(at).ok_or(Stop::Thrown(line))?;
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(line))?;
    crate::map_load::voices::assign_voice(player, record, entry.name)
        .ok_or(Stop::Untranslated(line))
}

/// Case 164: character A's head becomes model `int(B)`, and it spawns at
/// once.
pub(crate) fn set_head_model(
    game: &mut Game,
    action: Action,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let first = floor_first(game, action, Site::SetHeadModel1)?;
    *mc = crate::trigger::RunnerClip::character(game.world, first.slot());
    let second = read(game.level, action, Side::Second, Site::SetHeadModel2)?;
    let model = int(&second, Site::SetHeadModel2)?;
    character_mut(game, &first, Site::SetHeadModel2)?
        .models
        .head = model;
    spawn(game, &first, Site::SetHeadModel3)
}

/// Case 165: character A's body becomes model `int(B)`, and it spawns at
/// once.
pub(crate) fn set_body_model(
    game: &mut Game,
    action: Action,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let first = floor_first(game, action, Site::SetBodyModel1)?;
    *mc = crate::trigger::RunnerClip::character(game.world, first.slot());
    let second = read(game.level, action, Side::Second, Site::SetBodyModel2)?;
    let model = int(&second, Site::SetBodyModel2)?;
    character_mut(game, &first, Site::SetBodyModel2)?
        .models
        .body = model;
    spawn(game, &first, Site::SetBodyModel3)
}

/// Case 166: character A's arms become model `int(B)`, and it spawns at
/// once. `B` is a local of the case.
pub(crate) fn set_arm_models(
    game: &mut Game,
    action: Action,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let first = floor_first(game, action, Site::SetArmModels1)?;
    let second = read(game.level, action, Side::Second, Site::SetArmModels2)?;
    let model = int(&second, Site::SetArmModels2)?;
    *mc = crate::trigger::RunnerClip::character(game.world, first.slot());
    let character = character_mut(game, &first, Site::SetArmModels3)?;
    character.models.arm1_upper = model.clone();
    character.models.arm1_lower = model.clone();
    character.models.arm2_upper = model.clone();
    character.models.arm2_lower = model;
    spawn(game, &first, Site::SetArmModels4)
}

/// Case 167: character A's legs and toe become model `int(B)`, and it
/// spawns at once. `B` is a local of the case.
pub(crate) fn set_leg_models(
    game: &mut Game,
    action: Action,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let first = floor_first(game, action, Site::SetLegModels1)?;
    let second = read(game.level, action, Side::Second, Site::SetLegModels2)?;
    let model = int(&second, Site::SetLegModels2)?;
    *mc = crate::trigger::RunnerClip::character(game.world, first.slot());
    let character = character_mut(game, &first, Site::SetLegModels3)?;
    character.models.leg1_upper = model.clone();
    character.models.leg1_middle = model.clone();
    character.models.leg1_lower = model.clone();
    character.models.leg2_upper = model.clone();
    character.models.leg2_middle = model.clone();
    character.models.leg2_lower = model.clone();
    character.models.toe = model;
    spawn(game, &first, Site::SetLegModels4)
}

/// Which parts cases 356, 357, 358 and 360 give a model, as cases 164 to
/// 167 do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModelParts {
    /// Case 356: the head.
    Head,
    /// Case 357: the body.
    Body,
    /// Case 358: both arms, upper and lower.
    Arms,
    /// Case 360: both legs and the toe.
    Legs,
}

/// The places of one of cases 356, 357, 358 and 360: the read of the
/// character's variable, the first store into the character, and
/// `spawn_player_immediately`.
fn model_lines(parts: ModelParts) -> (Site, Site, Site) {
    match parts {
        ModelParts::Head => (Site::ModelLines1, Site::ModelLines2, Site::ModelLines3),
        ModelParts::Body => (Site::ModelLines4, Site::ModelLines5, Site::ModelLines6),
        ModelParts::Arms => (Site::ModelLines7, Site::ModelLines8, Site::ModelLines9),
        ModelParts::Legs => (Site::ModelLines10, Site::ModelLines11, Site::ModelLines12),
    }
}

/// Cases 356, 357, 358 and 360: the character variable A names, floored,
/// gets the model variable B names, floored, for its head (356), body
/// (357), arms (358) or legs and toe (360), each part reading the
/// variable anew, and spawns at once. A and B are the values the runner
/// read before the `switch`; `mc` is the runner's `var` local. A
/// character that does not exist throws at its first part.
pub(crate) fn set_models_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    parts: ModelParts,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let (read, store, spawned) = model_lines(parts);
    let arrays = &game.state.level_variables.arrays;
    let index =
        js_floor(crate::trigger::variables::variable_of(game, first, read)?.to_number(arrays));
    *mc = crate::trigger::RunnerClip::character(game.world, crate::atom::slot(index));
    let model_of = |game: &Game| -> Result<CharacterValue, Stop> {
        let value = crate::trigger::variables::variable_of(game, second, store)?;
        Ok(CharacterValue::number(js_floor(
            value.to_number(&game.state.level_variables.arrays),
        )))
    };
    let character = TargetValue::Number(index);
    match parts {
        ModelParts::Head => {
            let model = model_of(game)?;
            character_mut(game, &character, store)?.models.head = model;
        }
        ModelParts::Body => {
            let model = model_of(game)?;
            character_mut(game, &character, store)?.models.body = model;
        }
        ModelParts::Arms => {
            for part in 0..ARM_PARTS {
                let model = model_of(game)?;
                let models = &mut character_mut(game, &character, store)?.models;
                let target = match part {
                    0 => &mut models.arm1_upper,
                    1 => &mut models.arm1_lower,
                    2 => &mut models.arm2_upper,
                    _ => &mut models.arm2_lower,
                };
                *target = model;
            }
        }
        ModelParts::Legs => {
            for part in 0..LEG_PARTS {
                let model = model_of(game)?;
                let models = &mut character_mut(game, &character, store)?.models;
                let target = match part {
                    0 => &mut models.leg1_upper,
                    1 => &mut models.leg1_middle,
                    2 => &mut models.leg1_lower,
                    3 => &mut models.leg2_upper,
                    4 => &mut models.leg2_middle,
                    5 => &mut models.leg2_lower,
                    _ => &mut models.toe,
                };
                *target = model;
            }
        }
    }
    spawn(game, &character, spawned)
}

/// The arm parts case 358 sets: upper and lower of each arm.
const ARM_PARTS: u32 = 4;

/// The leg parts case 360 sets: three of each leg and the toe.
const LEG_PARTS: u32 = 7;

/// Case 318: character A cannot be hit. `mc` is the runner's local.
pub(crate) fn make_unhittable(
    game: &mut Game,
    action: Action,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::MakeUnhittable1)?;
    *mc = crate::trigger::RunnerClip::character(game.world, first.slot());
    character_mut(game, &first, Site::MakeUnhittable2)?.can_be_hit = false;
    Ok(())
}

/// Case 319: character A can be hit. `mc` is the runner's local.
pub(crate) fn make_hittable(
    game: &mut Game,
    action: Action,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::MakeHittable1)?;
    *mc = crate::trigger::RunnerClip::character(game.world, first.slot());
    character_mut(game, &first, Site::MakeHittable2)?.can_be_hit = true;
    Ok(())
}

/// Cases 321 and 322: character A cannot drop its guns (321) or can
/// (322). `mc` is the runner's local.
pub(crate) fn set_gun_drops(
    game: &mut Game,
    action: Action,
    case: u32,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let lines = if case == NO_GUN_DROPS {
        (Site::SetGunDrops1, Site::SetGunDrops2)
    } else {
        (Site::SetGunDrops3, Site::SetGunDrops4)
    };
    let first = parse_integer(game.level, action, Side::First, lines.0)?;
    *mc = crate::trigger::RunnerClip::character(game.world, first.slot());
    character_mut(game, &first, lines.1)?.can_drop_guns = case != NO_GUN_DROPS;
    Ok(())
}

/// The case that keeps a character's guns; 322 lets it drop them.
const NO_GUN_DROPS: u32 = 321;

/// Case 374: character A's stability becomes B, through the runner's
/// `Number`, which is `parseFloat`. A and B are the values the runner
/// read before the `switch`.
pub(crate) fn set_stability(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    character_mut(game, first, Site::SetStability)?;
    let stability = second.parse_float();
    character_mut(game, first, Site::SetStability)?.stability = stability;
    Ok(())
}

/// Case 537: the runner's local A becomes `Math.floor` of variable A, the
/// local B `String(B)`, `mc` (the runner's `var` local) character A, whose
/// voice becomes `voices[B]`, with no `hasOwnProperty` test (case 272 has
/// one): a key `voices` does not own gives `undefined`, or a property of
/// `Object.prototype`, whose lists a later read of them finds missing and
/// throws. A character that does not exist throws at the write.
pub(crate) fn set_voice_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = js_floor(
        crate::trigger::variables::variable_of(game, first, Site::SetVoiceByVariable1)?
            .to_number(arrays),
    );
    let key = second
        .to_text()
        .ok_or(Stop::Untranslated(Site::SetVoiceByVariable2))?;
    *mc = crate::trigger::RunnerClip::character(game.world, crate::atom::slot(index));
    let at = crate::atom::slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::SetVoiceByVariable3))?;
    let found = crate::map_load::voices::look_up(&key);
    let player = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::SetVoiceByVariable3))?;
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(Site::SetVoiceByVariable3))?;
    crate::map_load::voices::assign_looked_up(player, record, found)
        .ok_or(Stop::Untranslated(Site::SetVoiceByVariable3))
}
