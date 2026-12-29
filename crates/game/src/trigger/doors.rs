//! Actions that move doors and regions.
//!
//! A door is one object of the original kept in two copies (see
//! [`crate::door_logic`]): `moving` is written to both, the target and
//! speed live in the clip only.
use crate::contact::Event;
use crate::region::Region;
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, parse_number};
use crate::trigger::{Action, Game, Stop};

/// `regions[v]`, copied.
fn region(game: &Game, value: &TargetValue, line: Site) -> Result<Region, Stop> {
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
    line: Site,
) -> Result<&'world mut Region, Stop> {
    value
        .slot()
        .and_then(|at| game.world.regions.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// The slot of `doors[v]`, where both copies exist.
fn door(game: &Game, value: &TargetValue, line: Site) -> Result<usize, Stop> {
    let at = value.slot().ok_or(Stop::Thrown(line))?;
    game.state.doors.get(at).ok_or(Stop::Thrown(line))?;
    game.level.doors.get(at).ok_or(Stop::Thrown(line))?;
    Ok(at)
}

/// Case 0: door A moves to region B's corner, with its start sound.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn move_door(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::MoveDoor1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::MoveDoor2)?;
    let at = door(game, &first, Site::MoveDoor3)?;
    let target = region(game, &second, Site::MoveDoor3)?;
    let clip = game
        .level
        .doors
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::MoveDoor3))?;
    clip.tarx = target.position_horizontal;
    clip.tary = target.position_vertical;
    clip.moving = true;
    game.state
        .doors
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::MoveDoor4))?
        .moving = true;
    let clip = game
        .level
        .doors
        .get(at)
        .ok_or(Stop::Thrown(Site::MoveDoor5))?;
    if clip.playsounds {
        if clip.vis {
            let moved = game
                .state
                .doors
                .get(at)
                .ok_or(Stop::Thrown(Site::MoveDoor6))?;
            let horizontal = moved.position_horizontal + moved.width / 2.0;
            let vertical = moved.position_vertical + moved.height / 2.0;
            let placement = crate::positioned_sound::place_sound(
                game.state,
                game.events,
                horizontal,
                vertical,
                crate::positioned_sound::Listing::Listed,
            )
            .ok_or(Stop::Thrown(Site::MoveDoorSound))?;
            if let Some(transform) = placement.played() {
                game.events
                    .push(Event::Trigger(TriggerEvent::DoorStartSound(
                        first.to_number(),
                        horizontal,
                        vertical,
                        transform,
                    )));
            }
        }
    }
    Ok(())
}

/// Case 1: door A moves at B per tick.
pub(crate) fn set_door_speed(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetDoorSpeed1)?;
    let speed = parse_number(game.level, action, Side::Second, Site::SetDoorSpeed2)?;
    let at = door(game, &first, Site::SetDoorSpeed3)?;
    game.level
        .doors
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::SetDoorSpeed3))?
        .maxspeed = speed;
    Ok(())
}

/// Case 2: region A moves to region B's corner.
pub(crate) fn move_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::MoveRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::MoveRegion2)?;
    region_mut(game, &first, Site::MoveRegion3)?;
    let target = region(game, &second, Site::MoveRegion3)?;
    region_mut(game, &first, Site::MoveRegion3)?.position_horizontal = target.position_horizontal;
    let target = region(game, &second, Site::MoveRegion4)?;
    region_mut(game, &first, Site::MoveRegion4)?.position_vertical = target.position_vertical;
    Ok(())
}

/// Case 18: region A moves so that its corner is region B's middle plus
/// half of A's own size.
pub(crate) fn center_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::CenterRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::CenterRegion2)?;
    region_mut(game, &first, Site::CenterRegion3)?;
    let target = region(game, &second, Site::CenterRegion3)?;
    let moved = region(game, &first, Site::CenterRegion3)?;
    region_mut(game, &first, Site::CenterRegion3)?.position_horizontal =
        target.position_horizontal + target.width / 2.0 + moved.width / 2.0;
    let target = region(game, &second, Site::CenterRegion4)?;
    let moved = region(game, &first, Site::CenterRegion4)?;
    region_mut(game, &first, Site::CenterRegion4)?.position_vertical =
        target.position_vertical + target.height / 2.0 + moved.height / 2.0;
    Ok(())
}

/// Case 98: region A moves so that its middle is door B's middle. Both
/// targets are converted and written back; a door or a region that does
/// not exist throws.
pub(crate) fn center_region_on_door(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::CenterRegionOnDoor1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::CenterRegionOnDoor2)?;
    let at = door(game, &second, Site::CenterRegionOnDoor3)?;
    let target = game
        .state
        .doors
        .get(at)
        .cloned()
        .ok_or(Stop::Thrown(Site::CenterRegionOnDoor3))?;
    let moved = region(game, &first, Site::CenterRegionOnDoor3)?;
    region_mut(game, &first, Site::CenterRegionOnDoor3)?.position_horizontal =
        target.position_horizontal + target.width / 2.0 - moved.width / 2.0;
    let at = door(game, &second, Site::CenterRegionOnDoor4)?;
    let target = game
        .state
        .doors
        .get(at)
        .cloned()
        .ok_or(Stop::Thrown(Site::CenterRegionOnDoor4))?;
    let moved = region(game, &first, Site::CenterRegionOnDoor4)?;
    region_mut(game, &first, Site::CenterRegionOnDoor4)?.position_vertical =
        target.position_vertical + target.height / 2.0 - moved.height / 2.0;
    Ok(())
}

/// Case 79: region A moves so that its middle is at the character that
/// started the trigger, `trigger_player_initiator`, which the global loop
/// index `action_loop_index` takes. Both targets are converted and
/// written back; B is not read again. A region or a starter that does not
/// exist throws.
pub(crate) fn center_region_on_starter(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(
        game.level,
        action,
        Side::First,
        Site::CenterRegionOnStarter1,
    )?;
    parse_integer(
        game.level,
        action,
        Side::Second,
        Site::CenterRegionOnStarter2,
    )?;
    game.state.action_loop_index = game.state.trigger_player_initiator;
    let horizontal = starter_of(game, Site::CenterRegionOnStarter3)?.position_horizontal;
    let moved = region(game, &first, Site::CenterRegionOnStarter3)?;
    region_mut(game, &first, Site::CenterRegionOnStarter3)?.position_horizontal =
        horizontal - moved.width / 2.0;
    let vertical = starter_of(game, Site::CenterRegionOnStarter4)?.position_vertical;
    let moved = region(game, &first, Site::CenterRegionOnStarter4)?;
    region_mut(game, &first, Site::CenterRegionOnStarter4)?.position_vertical =
        vertical - moved.height / 2.0;
    Ok(())
}

/// `mens[action_loop_index]`; one that does not exist throws at
/// `line`.
fn starter_of(game: &Game, line: Site) -> Result<crate::contact::Player, Stop> {
    crate::atom::slot(game.state.action_loop_index)
        .and_then(|at| game.world.mens.get(at))
        .cloned()
        .ok_or(Stop::Thrown(line))
}

/// Case 82: a shot at door A calls trigger B.
pub(crate) fn set_shot_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetShotTrigger1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetShotTrigger2)?;
    let at = door(game, &first, Site::SetShotTrigger3)?;
    let onshot = second.to_held_number(Site::SetShotTrigger3)?;
    game.level
        .doors
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::SetShotTrigger3))?
        .onshot = onshot;
    Ok(())
}

/// Cases 85 and 86: door A plays its sounds (86) or not (85).
pub(crate) fn set_door_sounds(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let lines = if case == DOOR_SOUNDS_OFF {
        (
            Site::SetDoorSounds1,
            Site::SetDoorSounds2,
            Site::SetDoorSounds3,
        )
    } else {
        (
            Site::SetDoorSounds4,
            Site::SetDoorSounds5,
            Site::SetDoorSounds6,
        )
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
const DOOR_SOUNDS_OFF: u32 = 85;
