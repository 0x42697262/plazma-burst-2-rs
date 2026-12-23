//! Actions on characters and vehicles: health, damage in a region,
//! hunting, bot actions and teams.
use crate::atom::{element, slot};
use crate::contact::{Event, Hit, Player, State};
use crate::last_shot_by_gun::LastShotByGun;
use crate::region::Region;
use crate::trigger::target::{Side, TargetValue, parse_integer};
use crate::trigger::{Action, Game, Stop, may_set_health};

/// `lastshot` of a character a region hurts: the body, `$АAНHe`.
///
/// Original: `$АAНHe`, game/scripts/frame2.js:4800–4800
const BODY: f64 = 3.0;

/// `lastshotbygun` of a character a region hurts, `$oеAIН`.
///
/// Original: `$oеAIН`, game/scripts/frame2.js:4793–4793
const NO_GUN: f64 = -16.0;

/// `hunt` of a character that hunts nobody.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:958–958
const NOBODY: f64 = -1.0;

/// `mens[v]`, copied.
fn character(game: &Game, value: &TargetValue, line: u32) -> Result<Player, Stop> {
    value
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .cloned()
        .ok_or(Stop::Thrown(line))
}

/// `mens[v]`.
fn character_mut<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: u32,
) -> Result<&'world mut Player, Stop> {
    value
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `mens[index]` of a loop over the characters.
fn looped<'world>(
    state: &State,
    mens: &'world mut [Player],
    line: u32,
) -> Result<&'world mut Player, Stop> {
    slot(state.action_loop_index)
        .and_then(|at| mens.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `regions[v]`, copied.
fn region(game: &Game, value: &TargetValue, line: u32) -> Result<Region, Stop> {
    value
        .slot()
        .and_then(|at| game.world.regions.get(at))
        .cloned()
        .ok_or(Stop::Thrown(line))
}

/// The four strict tests of a point inside a region.
fn is_inside(horizontal: f64, vertical: f64, place: &Region) -> bool {
    horizontal > place.position_horizontal
        && horizontal < place.position_horizontal + place.width
        && vertical > place.position_vertical
        && vertical < place.position_vertical + place.height
}

/// Where a character stands for the region tests: its position while it
/// stands (`stability>0&&hea>0`), else its toe atom. The second value
/// says which.
fn standing_point(game: &Game, character: &Player) -> (f64, f64, bool) {
    if character.stability > 0.0 && character.hea > 0.0 {
        return (
            character.position_horizontal,
            character.position_vertical,
            true,
        );
    }
    let horizontal = element(&game.world.atoms.ax, character.b_toe).unwrap_or(f64::NAN);
    let vertical = element(&game.world.atoms.ay, character.b_toe).unwrap_or(f64::NAN);
    (horizontal, vertical, false)
}

/// Case 3: vehicle A's health becomes B percent of its share of its
/// maximum, `hea/hmax*100*B`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:177–182
pub(crate) fn scale_vehicle_health(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 178)?;
    let second = parse_integer(game.level, action, Side::Second, 179)?;
    let vehicle = first
        .slot()
        .and_then(|at| game.world.vehicles.get_mut(at))
        .ok_or(Stop::Thrown(181))?;
    vehicle.hea = vehicle.hea / vehicle.hmax * 100.0 * second.to_number();
    Ok(())
}

/// Case 4: character A's health becomes B percent of its maximum, unless
/// it is dead or the match forces the health.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:183–192
pub(crate) fn set_health_percent(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 184)?;
    let second = parse_integer(game.level, action, Side::Second, 185)?;
    if !may_set_health(game.state, 187)? {
        return Ok(());
    }
    let target = character_mut(game, &first, 190)?;
    if !target.dead {
        target.hea = target.hmax / 100.0 * second.to_number();
    }
    Ok(())
}

/// Case 6: every character standing in region B loses A health, its
/// last hit the body; only the local player, or characters that are not
/// players, in a match. A character down on the floor is tested by its
/// toe and keeps its `lastshotbygun`. The loop index is the global
/// `$Осрcр`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:199–243
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn damage_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 200)?;
    let second = parse_integer(game.level, action, Side::Second, 201)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let index = game.state.action_loop_index;
        let current = looped(game.state, &mut game.world.mens, 204)?.clone();
        if current.io {
            let (horizontal, vertical, is_standing) = standing_point(game, &current);
            let line = if is_standing {
                208
            } else {
                226
            };
            let place = region(game, &second, line)?;
            if is_inside(horizontal, vertical, &place) {
                let may_hurt =
                    !game.state.mp_mode || game.state.mp_myid == index || !current.isplayer;
                if may_hurt {
                    let target = looped(game.state, &mut game.world.mens, 216)?;
                    target.hea -= first.to_number();
                    target.lastshot = Hit::Number(BODY);
                    if is_standing {
                        target.lastshotbygun = LastShotByGun::Number(NO_GUN);
                    }
                }
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// Case 23: character A's health becomes B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:691–696
pub(crate) fn set_health(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 692)?;
    let second = parse_integer(game.level, action, Side::Second, 693)?;
    character_mut(game, &first, 695)?;
    let health = second.to_held_number(695)?;
    character_mut(game, &first, 695)?.hea = health;
    Ok(())
}

/// Case 29: every character of another team than character A that
/// stands in region B and hunts nobody hunts A. The loop index is the
/// global `$Осрcр`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:942–974
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn hunt_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 943)?;
    let second = parse_integer(game.level, action, Side::Second, 944)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, 948)?.clone();
        if current.io {
            let hunted = character(game, &first, 949)?;
            if current.team != hunted.team {
                let (horizontal, vertical, is_standing) = standing_point(game, &current);
                let line = if is_standing {
                    953
                } else {
                    964
                };
                let place = region(game, &second, line)?;
                if is_inside(horizontal, vertical, &place) {
                    let hunts_nobody = current.hunt == NOBODY;
                    if hunts_nobody {
                        let hunt = first.to_held_number(959)?;
                        looped(game.state, &mut game.world.mens, 959)?.hunt = hunt;
                    }
                }
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// Case 32: character A's bot action becomes B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1109–1119
pub(crate) fn set_bot_action(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1110)?;
    let second = parse_integer(game.level, action, Side::Second, 1111)?;
    character_mut(game, &first, 1114)?;
    let botaction = second.to_held_number(1114)?;
    character_mut(game, &first, 1114)?.botaction = botaction;
    Ok(())
}

/// Case 33: character A joins team B: its character properties again,
/// spawned at once, and every character's team color. The loop index
/// `i4` is a local of the case.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1120–1139
pub(crate) fn set_team(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1122)?;
    let second = parse_integer(game.level, action, Side::Second, 1123)?;
    if character(game, &first, 1126)?.io {
        let team = second.to_held_number(1128)?;
        character_mut(game, &first, 1128)?.team = team;
        let at = first.slot().ok_or(Stop::Thrown(1130))?;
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
        .map_err(|_| Stop::Untranslated(1130))?;
        game.events.push(Event::LoadMap(map_events));
        crate::spawn::spawn_player_immediately(
            game.state,
            game.world,
            game.events,
            first.to_number(),
        )
        .ok_or(Stop::Untranslated(1132))?;
        let mut index = 0.0;
        while index < game.state.playerstotal {
            let listed = slot(index)
                .and_then(|at| game.world.mens.get(at))
                .ok_or(Stop::Thrown(1135))?;
            if listed.io {
                game.events.push(Event::UpdateTeamColor(index));
            }
            index += 1.0;
        }
    }
    Ok(())
}

/// Case 48: character A's health and maximum health are scaled by B
/// percent, unless it is dead or the match forces the health.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1388–1400
pub(crate) fn scale_health(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1389)?;
    let second = parse_integer(game.level, action, Side::Second, 1390)?;
    if !may_set_health(game.state, 1392)? {
        return Ok(());
    }
    let target = character_mut(game, &first, 1395)?;
    if !target.dead {
        target.hea *= second.to_number() / 100.0;
        target.hmax *= second.to_number() / 100.0;
    }
    Ok(())
}
