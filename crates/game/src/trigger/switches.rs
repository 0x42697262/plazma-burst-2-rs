//! Actions that switch triggers and timers on and off, set their calls
//! and delays, and call a trigger.
use crate::region::{Timer, Trigger};
use crate::trigger::target::{Side, TargetValue, parse_integer};
use crate::trigger::{Action, Game, Runner, Stop};

/// `triggers[v]`.
fn trigger<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: u32,
) -> Result<&'world mut Trigger, Stop> {
    value
        .slot()
        .and_then(|at| game.world.triggers.get_mut(at))
        .and_then(Option::as_mut)
        .ok_or(Stop::Thrown(line))
}

/// `timers[v]`.
fn timer<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: u32,
) -> Result<&'world mut Timer, Stop> {
    value
        .slot()
        .and_then(|at| game.world.timers.get_mut(at))
        .and_then(Option::as_mut)
        .ok_or(Stop::Thrown(line))
}

/// Cases 8 and 17: both targets through `$eАеА0`, and nothing else.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:385–388 and 654–659
pub(crate) fn convert_targets(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let lines = if case == 8 {
        (386, 387)
    } else {
        (655, 656)
    };
    parse_integer(game.level, action, Side::First, lines.0)?;
    parse_integer(game.level, action, Side::Second, lines.1)?;
    Ok(())
}

/// Case 19: switch trigger A off.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:667–672
pub(crate) fn disable_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 668)?;
    parse_integer(game.level, action, Side::Second, 669)?;
    trigger(game, &first, 671)?.enabledd = false;
    Ok(())
}

/// Case 20: switch trigger A on.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:673–678
pub(crate) fn enable_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 674)?;
    parse_integer(game.level, action, Side::Second, 675)?;
    trigger(game, &first, 677)?.enabledd = true;
    Ok(())
}

/// Case 21: trigger A has no calls left.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:679–684
pub(crate) fn stop_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 680)?;
    parse_integer(game.level, action, Side::Second, 681)?;
    trigger(game, &first, 683)?.maxcalls = 0.0;
    Ok(())
}

/// Case 22: trigger A has B calls left.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:685–690
pub(crate) fn set_trigger_calls(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 686)?;
    let second = parse_integer(game.level, action, Side::Second, 687)?;
    trigger(game, &first, 689)?;
    let value = second.to_held_number(689)?;
    trigger(game, &first, 689)?.maxcalls = value;
    Ok(())
}

/// Case 25: start timer A.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:715–723
pub(crate) fn start_timer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 716)?;
    parse_integer(game.level, action, Side::Second, 717)?;
    timer(game, &first, 721)?.enabledd = true;
    Ok(())
}

/// Case 26: stop timer A.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:724–730
pub(crate) fn stop_timer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 725)?;
    parse_integer(game.level, action, Side::Second, 726)?;
    timer(game, &first, 728)?.enabledd = false;
    Ok(())
}

/// Case 27: timer A calls every B ticks.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:731–740
pub(crate) fn set_timer_delay(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 732)?;
    let second = parse_integer(game.level, action, Side::Second, 733)?;
    timer(game, &first, 735)?;
    let value = second.to_held_number(735)?;
    timer(game, &first, 735)?.ddelay = value;
    Ok(())
}

/// Case 44: timer A counts from 0 again.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1329–1337
pub(crate) fn restart_timer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1330)?;
    parse_integer(game.level, action, Side::Second, 1331)?;
    timer(game, &first, 1333)?.ticknew = 0.0;
    Ok(())
}

/// Case 46: timer A has B calls left.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1344–1353
pub(crate) fn set_timer_calls(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1345)?;
    let second = parse_integer(game.level, action, Side::Second, 1346)?;
    timer(game, &first, 1348)?;
    let value = second.to_held_number(1348)?;
    timer(game, &first, 1348)?.maxcalls = value;
    Ok(())
}

/// Case 99: call trigger A, which runs before this trigger's next action.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2268–2271
pub(crate) fn call_trigger(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2269)?;
    let target = first.to_use_target().ok_or(Stop::Untranslated(2270))?;
    runner.push(target);
    Ok(())
}
