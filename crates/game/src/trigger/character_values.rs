//! Actions that set a character's numbers from variables: its health,
//! bot action, armor, target point, the health of its parts (with the
//! hit they take) and its antigravity.
use crate::contact::Player;
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::site::Site;
use crate::trigger::character_hits::HitPart;
use crate::trigger::characters::region;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Stop};
use pb2_js_number::js_floor;

/// `Math.floor` of variable `name`.
fn floored_variable(game: &Game, name: &TargetValue, line: Site) -> Result<f64, Stop> {
    let value = variable_of(game, name, line)?;
    Ok(js_floor(
        value.to_number(&game.state.level_variables.arrays),
    ))
}

/// `mens[index]`; one that does not exist throws at `line`.
fn character_mut<'world>(
    game: &'world mut Game,
    index: f64,
    line: Site,
) -> Result<&'world mut Player, Stop> {
    crate::atom::slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// Which number of a character cases 513, 517 and 522 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CharacterNumber {
    /// Case 513: `hea`, from `Math.floor` of variable B.
    Health,
    /// Case 517: `botaction`, from `Math.floor(B)`.
    BotAction,
    /// Case 522: `armored`, from `Math.floor(B)`.
    Armor,
}

/// Cases 513, 517 and 522: the runner's local A becomes `Math.floor` of
/// variable A and B the floored number, and character A takes it. A
/// character that does not exist throws at the write.
pub(crate) fn set_character_number(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    number: CharacterNumber,
) -> Result<(), Stop> {
    let line = match number {
        CharacterNumber::Health => Site::SetCharacterNumber1,
        CharacterNumber::BotAction => Site::SetCharacterNumber2,
        CharacterNumber::Armor => Site::SetCharacterNumber3,
    };
    let (first, second) = targets;
    let index = floored_variable(game, first, line)?;
    let value = match number {
        CharacterNumber::Health => floored_variable(game, second, line)?,
        CharacterNumber::BotAction | CharacterNumber::Armor => js_floor(second.to_number()),
    };
    let character = character_mut(game, index, line)?;
    match number {
        CharacterNumber::Health => character.hea = value,
        CharacterNumber::BotAction => character.botaction = value,
        CharacterNumber::Armor => character.armored = value,
    }
    Ok(())
}

/// Case 525: character `Math.floor` of variable A aims at a random point
/// of region `Math.floor(B)` (`tarx`, `tary`): its corner plus its width
/// and height times a draw each. The draws come before the write, so a
/// character that does not exist throws after them; a region that does
/// not exist throws before.
pub(crate) fn aim_into_region_randomly(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = floored_variable(game, first, Site::AimIntoRegionRandomly1)?;
    let area = TargetValue::Number(js_floor(second.to_number()));
    let found = region(game, &area, Site::AimIntoRegionRandomly1)?;
    let draw = game
        .state
        .random()
        .ok_or(Stop::Untranslated(Site::AimIntoRegionRandomly1))?;
    let horizontal = found.position_horizontal + found.width * draw;
    character_mut(game, index, Site::AimIntoRegionRandomly1)?.tarx = horizontal;
    let found = region(game, &area, Site::AimIntoRegionRandomly2)?;
    let draw = game
        .state
        .random()
        .ok_or(Stop::Untranslated(Site::AimIntoRegionRandomly2))?;
    let vertical = found.position_vertical + found.height * draw;
    character_mut(game, index, Site::AimIntoRegionRandomly2)?.tary = vertical;
    Ok(())
}

/// Cases 527 to 530: character `Math.floor` of variable A's head, arms,
/// body or legs lose `Math.floor` of variable B health, and the
/// character takes the hit (`Hurt`, with its default strength). A
/// character that does not exist throws.
pub(crate) fn hurt_part_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    part: HitPart,
) -> Result<(), Stop> {
    let (line, hurt_line) = match part {
        HitPart::Head => (Site::HurtPartByVariables1, Site::HurtPartByVariables2),
        HitPart::Arms => (Site::HurtPartByVariables3, Site::HurtPartByVariables4),
        HitPart::Body => (Site::HurtPartByVariables5, Site::HurtPartByVariables6),
        HitPart::Legs => (Site::HurtPartByVariables7, Site::HurtPartByVariables8),
    };
    let (first, second) = targets;
    let index = floored_variable(game, first, line)?;
    let damage = floored_variable(game, second, line)?;
    let character = character_mut(game, index, line)?;
    let health = match part {
        HitPart::Head => &mut character.hp_head,
        HitPart::Arms => &mut character.hp_arms,
        HitPart::Body => &mut character.hp_body,
        HitPart::Legs => &mut character.hp_legs,
    };
    *health -= damage;
    hurt(
        game.state,
        game.world,
        game.events,
        index,
        DEFAULT_HURT_POWER,
        game.clock.0,
    )
    .ok_or(Stop::Untranslated(hurt_line))
}

/// Which antigravity number cases 535 and 536 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Antigravity {
    /// Case 535: `antigravity`.
    Strength,
    /// Case 536: `antigravity_radius`.
    Radius,
}

/// Cases 535 and 536: character `Math.floor` of variable A takes
/// `Number` (the runner's `parseFloat`) of variable B as its antigravity
/// or its antigravity's radius. A character that does not exist throws.
pub(crate) fn set_antigravity(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    antigravity: Antigravity,
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let line = match antigravity {
        Antigravity::Strength => Site::SetAntigravity1,
        Antigravity::Radius => Site::SetAntigravity2,
    };
    let (first, second) = targets;
    let index = floored_variable(game, first, line)?;
    let value = variable_of(game, second, line)?.parse_float(&game.state.level_variables.arrays);
    *mc = crate::trigger::RunnerClip::character(game.world, crate::atom::slot(index));
    let character = character_mut(game, index, line)?;
    match antigravity {
        Antigravity::Strength => character.antigravity = value,
        Antigravity::Radius => character.antigravity_radius = value,
    }
    Ok(())
}

/// Cases 270 and 271: character `parse_integer(A)` takes `parseFloat(B)`
/// as its antigravity or its antigravity's radius; both targets are
/// converted and written back. A character that does not exist throws.
pub(crate) fn set_antigravity_from_targets(
    game: &mut Game,
    action: crate::trigger::Action,
    antigravity: Antigravity,
) -> Result<(), Stop> {
    let line = match antigravity {
        Antigravity::Strength => Site::SetAntigravityFromTargets1,
        Antigravity::Radius => Site::SetAntigravityFromTargets2,
    };
    let first = crate::trigger::target::parse_integer(
        game.level,
        action,
        crate::trigger::target::Side::First,
        line,
    )?;
    let value = crate::trigger::target::parse_number(
        game.level,
        action,
        crate::trigger::target::Side::Second,
        line,
    )?;
    let character = character_mut(game, first.to_number(), line)?;
    match antigravity {
        Antigravity::Strength => character.antigravity = value,
        Antigravity::Radius => character.antigravity_radius = value,
    }
    Ok(())
}
