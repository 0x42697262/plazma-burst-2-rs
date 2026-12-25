//! Actions that move doors and regions.
//!
//! A door is one object of the original kept in two copies (see
//! [`crate::door_logic`]): `moving` is written to both, the target and
//! speed live in the clip only.
use crate::contact::Event;
use crate::region::Region;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, parse_number};
use crate::trigger::{Action, Game, Stop};

/// `regions[v]`, copied.
fn region(game: &Game, value: &TargetValue, line: u32) -> Result<Region, Stop> {
    value
        .slot()
        .and_then(|at| game.world.regions.get(at))
        .cloned()
        .ok_or(Stop::Thrown(line))
}

/// `regions[v]`.
fn region_mut<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: u32,
) -> Result<&'world mut Region, Stop> {
    value
        .slot()
        .and_then(|at| game.world.regions.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// The slot of `doors[v]`, where both copies exist.
fn door(game: &Game, value: &TargetValue, line: u32) -> Result<usize, Stop> {
    let at = value.slot().ok_or(Stop::Thrown(line))?;
    game.state.doors.get(at).ok_or(Stop::Thrown(line))?;
    game.level.doors.get(at).ok_or(Stop::Thrown(line))?;
    Ok(at)
}

/// Case 0: door A moves to region B's corner, with its start sound.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:139–163
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn move_door(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 142)?;
    let second = parse_integer(game.level, action, Side::Second, 143)?;
    let at = door(game, &first, 151)?;
    let target = region(game, &second, 151)?;
    let clip = game.level.doors.get_mut(at).ok_or(Stop::Thrown(151))?;
    clip.tarx = target.position_horizontal;
    clip.tary = target.position_vertical;
    clip.moving = true;
    game.state
        .doors
        .get_mut(at)
        .ok_or(Stop::Thrown(153))?
        .moving = true;
    let clip = game.level.doors.get(at).ok_or(Stop::Thrown(155))?;
    if clip.playsounds {
        if clip.vis {
            let moved = game.state.doors.get(at).ok_or(Stop::Thrown(159))?;
            let horizontal = moved.position_horizontal + moved.width / 2.0;
            let vertical = moved.position_vertical + moved.height / 2.0;
            game.events
                .push(Event::Trigger(TriggerEvent::DoorStartSound(
                    first.to_number(),
                    horizontal,
                    vertical,
                )));
        }
    }
    Ok(())
}

/// Case 1: door A moves at B per tick.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:164–169
pub(crate) fn set_door_speed(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 165)?;
    let speed = parse_number(game.level, action, Side::Second, 166)?;
    let at = door(game, &first, 168)?;
    game.level
        .doors
        .get_mut(at)
        .ok_or(Stop::Thrown(168))?
        .maxspeed = speed;
    Ok(())
}

/// Case 2: region A moves to region B's corner.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:170–176
pub(crate) fn move_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 171)?;
    let second = parse_integer(game.level, action, Side::Second, 172)?;
    region_mut(game, &first, 174)?;
    let target = region(game, &second, 174)?;
    region_mut(game, &first, 174)?.position_horizontal = target.position_horizontal;
    let target = region(game, &second, 175)?;
    region_mut(game, &first, 175)?.position_vertical = target.position_vertical;
    Ok(())
}

/// Case 18: region A moves so that its corner is region B's middle plus
/// half of A's own size.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:660–666
pub(crate) fn center_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 661)?;
    let second = parse_integer(game.level, action, Side::Second, 662)?;
    region_mut(game, &first, 664)?;
    let target = region(game, &second, 664)?;
    let moved = region(game, &first, 664)?;
    region_mut(game, &first, 664)?.position_horizontal =
        target.position_horizontal + target.width / 2.0 + moved.width / 2.0;
    let target = region(game, &second, 665)?;
    let moved = region(game, &first, 665)?;
    region_mut(game, &first, 665)?.position_vertical =
        target.position_vertical + target.height / 2.0 + moved.height / 2.0;
    Ok(())
}

/// Case 79: region A moves so that its middle is at the character that
/// started the trigger, `trigger_player_initiator`, which the global loop
/// index `$Осрcр` takes. Both targets are converted and written back; B
/// is not read again. A region or a starter that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2051–2060
pub(crate) fn center_region_on_starter(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2052)?;
    parse_integer(game.level, action, Side::Second, 2053)?;
    game.state.action_loop_index = game.state.trigger_player_initiator;
    let horizontal = starter_of(game, 2057)?.position_horizontal;
    let moved = region(game, &first, 2057)?;
    region_mut(game, &first, 2057)?.position_horizontal = horizontal - moved.width / 2.0;
    let vertical = starter_of(game, 2058)?.position_vertical;
    let moved = region(game, &first, 2058)?;
    region_mut(game, &first, 2058)?.position_vertical = vertical - moved.height / 2.0;
    Ok(())
}

/// `mens[$Осрcр]`; one that does not exist throws at `line`.
fn starter_of(game: &Game, line: u32) -> Result<crate::contact::Player, Stop> {
    crate::atom::slot(game.state.action_loop_index)
        .and_then(|at| game.world.mens.get(at))
        .cloned()
        .ok_or(Stop::Thrown(line))
}

/// Case 82: a shot at door A calls trigger B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2077–2082
pub(crate) fn set_shot_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2078)?;
    let second = parse_integer(game.level, action, Side::Second, 2079)?;
    let at = door(game, &first, 2081)?;
    let onshot = second.to_held_number(2081)?;
    game.level
        .doors
        .get_mut(at)
        .ok_or(Stop::Thrown(2081))?
        .onshot = onshot;
    Ok(())
}

/// Cases 85 and 86: door A plays its sounds (86) or not (85).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2095–2106
pub(crate) fn set_door_sounds(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let lines = if case == DOOR_SOUNDS_OFF {
        (2096, 2097, 2099)
    } else {
        (2102, 2103, 2105)
    };
    let first = parse_integer(game.level, action, Side::First, lines.0)?;
    parse_integer(game.level, action, Side::Second, lines.1)?;
    let at = door(game, &first, lines.2)?;
    game.level
        .doors
        .get_mut(at)
        .ok_or(Stop::Thrown(lines.2))?
        .playsounds = case != DOOR_SOUNDS_OFF;
    Ok(())
}

/// The case that silences a door; 86 lets it play.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2095–2095
const DOOR_SOUNDS_OFF: u32 = 85;
