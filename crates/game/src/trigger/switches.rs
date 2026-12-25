//! Actions that switch triggers and timers on and off, set their calls
//! and delays, and call a trigger.
use crate::region::{Timer, Trigger};
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, parse_integer};
use crate::trigger::{Action, Game, Runner, Stop};

/// `triggers[v]`.
fn trigger<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: Site,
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
    line: Site,
) -> Result<&'world mut Timer, Stop> {
    value
        .slot()
        .and_then(|at| game.world.timers.get_mut(at))
        .and_then(Option::as_mut)
        .ok_or(Stop::Thrown(line))
}

/// Cases 8 and 17: both targets through `parse_integer`, and
/// nothing else.
pub(crate) fn convert_targets(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let lines = if case == 8 {
        (Site::ConvertTargets1, Site::ConvertTargets2)
    } else {
        (Site::ConvertTargets3, Site::ConvertTargets4)
    };
    parse_integer(game.level, action, Side::First, lines.0)?;
    parse_integer(game.level, action, Side::Second, lines.1)?;
    Ok(())
}

/// Case 19: switch trigger A off.
pub(crate) fn disable_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::DisableTrigger1)?;
    parse_integer(game.level, action, Side::Second, Site::DisableTrigger2)?;
    trigger(game, &first, Site::DisableTrigger3)?.enabledd = false;
    Ok(())
}

/// Case 20: switch trigger A on.
pub(crate) fn enable_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::EnableTrigger1)?;
    parse_integer(game.level, action, Side::Second, Site::EnableTrigger2)?;
    trigger(game, &first, Site::EnableTrigger3)?.enabledd = true;
    Ok(())
}

/// Case 21: trigger A has no calls left.
pub(crate) fn stop_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::StopTrigger1)?;
    parse_integer(game.level, action, Side::Second, Site::StopTrigger2)?;
    trigger(game, &first, Site::StopTrigger3)?.maxcalls = 0.0;
    Ok(())
}

/// Case 22: trigger A has B calls left.
pub(crate) fn set_trigger_calls(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetTriggerCalls1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetTriggerCalls2)?;
    trigger(game, &first, Site::SetTriggerCalls3)?;
    let value = second.to_held_number(Site::SetTriggerCalls3)?;
    trigger(game, &first, Site::SetTriggerCalls3)?.maxcalls = value;
    Ok(())
}

/// Case 25: start timer A.
pub(crate) fn start_timer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::StartTimer1)?;
    parse_integer(game.level, action, Side::Second, Site::StartTimer2)?;
    timer(game, &first, Site::StartTimer3)?.enabledd = true;
    Ok(())
}

/// Case 26: stop timer A.
pub(crate) fn stop_timer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::StopTimer1)?;
    parse_integer(game.level, action, Side::Second, Site::StopTimer2)?;
    timer(game, &first, Site::StopTimer3)?.enabledd = false;
    Ok(())
}

/// Case 27: timer A calls every B ticks.
pub(crate) fn set_timer_delay(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetTimerDelay1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetTimerDelay2)?;
    timer(game, &first, Site::SetTimerDelay3)?;
    let value = second.to_held_number(Site::SetTimerDelay3)?;
    timer(game, &first, Site::SetTimerDelay3)?.ddelay = value;
    Ok(())
}

/// Case 44: timer A counts from 0 again.
pub(crate) fn restart_timer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::RestartTimer1)?;
    parse_integer(game.level, action, Side::Second, Site::RestartTimer2)?;
    timer(game, &first, Site::RestartTimer3)?.ticknew = 0.0;
    Ok(())
}

/// Case 46: timer A has B calls left.
pub(crate) fn set_timer_calls(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetTimerCalls1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetTimerCalls2)?;
    timer(game, &first, Site::SetTimerCalls3)?;
    let value = second.to_held_number(Site::SetTimerCalls3)?;
    timer(game, &first, Site::SetTimerCalls3)?.maxcalls = value;
    Ok(())
}

/// Case 99: call trigger A, which runs before this trigger's next action.
pub(crate) fn call_trigger(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::CallTrigger1)?;
    let target = first
        .to_use_target()
        .ok_or(Stop::Untranslated(Site::CallTrigger2))?;
    runner.push(target);
    Ok(())
}
