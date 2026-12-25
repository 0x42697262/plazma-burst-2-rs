//! Actions on characters and vehicles: health, damage in a region,
//! hunting, bot actions and teams.
use crate::atom::{element, slot};
use crate::contact::{Event, Hit, Player, State, Subject};
use crate::last_shot_by_gun::LastShotByGun;
use crate::region::Region;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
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
pub(crate) fn looped<'world>(
    state: &State,
    mens: &'world mut [Player],
    line: u32,
) -> Result<&'world mut Player, Stop> {
    slot(state.action_loop_index)
        .and_then(|at| mens.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `regions[v]`, copied.
pub(crate) fn region(game: &Game, value: &TargetValue, line: u32) -> Result<Region, Stop> {
    value
        .slot()
        .and_then(|at| game.world.regions.get(at))
        .cloned()
        .ok_or(Stop::Thrown(line))
}

/// The four strict tests of a point inside a region.
pub(crate) fn is_inside(horizontal: f64, vertical: f64, place: &Region) -> bool {
    horizontal > place.position_horizontal
        && horizontal < place.position_horizontal + place.width
        && vertical > place.position_vertical
        && vertical < place.position_vertical + place.height
}

/// Where a character stands for the region tests: its position while it
/// stands (`stability>0&&hea>0`), else its toe atom. The second value
/// says which.
pub(crate) fn standing_point(game: &Game, character: &Player) -> (f64, f64, bool) {
    if character.stability > 0.0 && character.hea > 0.0 {
        return (
            character.position_horizontal,
            character.position_vertical,
            true,
        );
    }
    let horizontal = element(&game.world.atoms.ax, character.b_toe)
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let vertical = element(&game.world.atoms.ay, character.b_toe)
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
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
        respawn_on_team(game, at, (1130, 1132))?;
        let mut index = 0.0;
        while index < game.state.playerstotal {
            let listed = slot(index)
                .and_then(|at| game.world.mens.get(at))
                .ok_or(Stop::Thrown(1135))?;
            if listed.io {
                crate::spawn::update_team_color(game.state, game.world, game.events, index)
                    .ok_or(Stop::Untranslated(1136))?;
            }
            index += 1.0;
        }
    }
    Ok(())
}

/// `update_char_props(mens[at])` and `spawn_player_immediately(mens[at])`
/// of a character that changed team, the lines `lines` of the case.
fn respawn_on_team(game: &mut Game, at: usize, lines: (u32, u32)) -> Result<(), Stop> {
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
    .map_err(|_| Stop::Untranslated(lines.0))?;
    game.events.push(Event::LoadMap(map_events));
    let index = crate::atom::index_value(at).ok_or(Stop::Untranslated(lines.1))?;
    crate::spawn::spawn_player_immediately(game.state, game.world, game.events, index)
        .ok_or(Stop::Untranslated(lines.1))
}

/// Case 507: the character variable A names, floored (`$НpНoс`), joins
/// team `Math.floor(B)`: its character properties again, spawned at once,
/// and the team color of every character in play, as case 33 but on any
/// character and with the global loop index `i4` (`$AMTT1`). A and B are
/// the runner's locals, which it writes back floored for the case's later
/// reads (here `index` and `team`); a character that does not exist
/// throws where its team is written.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:5542–5557
pub(crate) fn set_team_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, &targets.0, 5543)?.to_number(arrays),
    );
    let team = pb2_js_number::js_floor(targets.1.to_number());
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(5545))?;
    game.world.mens.get_mut(at).ok_or(Stop::Thrown(5545))?.team = team;
    respawn_on_team(game, at, (5546, 5547))?;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.playerstotal {
        let index = game.state.i4;
        let listed = slot(index)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(5551))?;
        if listed.io {
            crate::spawn::update_team_color(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(5553))?;
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}

/// Case 451: character A's sword swing time `sword_life` becomes
/// `Number` (the runner's `parseFloat`) of variable B. A and B are the
/// values the runner read before the `switch`, A not converted, so a text
/// that is not an index names no character and throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:5004–5006
pub(crate) fn set_sword_life(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let life = crate::trigger::variables::variable_of(game, second, 5005)?.parse_float(arrays);
    first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(5005))?
        .sword_life = life;
    Ok(())
}

/// Case 521: the character variable A names, floored (`$НpНoс`), takes
/// the mobility `Number` (`parseFloat`) of variable B. A and B are the
/// runner's locals, which it writes back converted for the case's later
/// read; a character that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:5917–5921
pub(crate) fn set_mobility_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, first, 5918)?.to_number(arrays),
    );
    let arrays = &game.state.level_variables.arrays;
    let mobility = crate::trigger::variables::variable_of(game, second, 5919)?.parse_float(arrays);
    slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(5920))?
        .mobility = mobility;
    Ok(())
}

/// Case 97: character A hunts character B, its `hunt` taking B's `idd`,
/// where B is an index from 0 up to `playerstotal`; both are converted
/// and written back. A character A that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2250–2257
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn set_hunt(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2251)?;
    let second = parse_integer(game.level, action, Side::Second, 2252)?;
    let target = second.to_number();
    if target >= 0.0 {
        if target < game.state.playerstotal {
            let idd = second
                .slot()
                .and_then(|at| game.world.mens.get(at))
                .ok_or(Stop::Thrown(2256))?
                .idd;
            character_mut(game, &first, 2256)?.hunt = idd;
        }
    }
    Ok(())
}

/// Case 375: character A's `stability` becomes `Number` (`parseFloat`)
/// of variable B. A and B are the values the runner read before the
/// `switch`, A not converted; a character that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4556–4558
pub(crate) fn set_stability_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let value = crate::trigger::variables::variable_of(game, second, 4557)?.parse_float(arrays);
    first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(4557))?
        .stability = value;
    Ok(())
}

/// Case 541: the character variable A names, floored (`$НpНoс`), takes
/// the jump scale `jump_scale` `Number` (`parseFloat`) of variable B,
/// through the runner's `var` local `mc`. A and B are the runner's
/// locals, written back converted; a character that does not exist
/// throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:6094–6099
pub(crate) fn set_jump_scale_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, first, 6095)?.to_number(arrays),
    );
    let arrays = &game.state.level_variables.arrays;
    let scale = crate::trigger::variables::variable_of(game, second, 6096)?.parse_float(arrays);
    slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(6098))?
        .jump_scale = scale;
    Ok(())
}

/// Case 145: variable A takes how many characters in play and alive have
/// their toe atom strictly inside region B, the global `$Осрcр` the loop
/// index and the runner's `var` local `c` the count. B is converted and
/// written back; a region that does not exist throws at the first
/// character in play and alive.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2543–2560
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn count_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, 2544)?;
    let mut count = 0.0;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, 2548)?.clone();
        if current.io {
            if current.hea > 0.0 {
                let toe = crate::atom::id_number(current.b_toe);
                let horizontal = element(&game.world.atoms.ax, toe)
                    .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
                let place = region(game, &second, 2552)?;
                let vertical = element(&game.world.atoms.ay, toe)
                    .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
                if is_inside(horizontal, vertical, &place) {
                    count += 1.0;
                }
            }
        }
        game.state.action_loop_index += 1.0;
    }
    crate::trigger::variables::set_first(
        game,
        action,
        crate::level_variables::VariableValue::Number(count),
        2558,
    )
}

/// Case 484: variable A takes the gun in hand `curwea` of character
/// `Math.floor(A)`, A naming both. A is the value the runner read before
/// the `switch`; a character that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:5306–5308
pub(crate) fn store_gun_in_hand(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, _) = targets;
    let index = pb2_js_number::js_floor(first.to_number());
    let gun = slot(index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(5307))?
        .curwea;
    let name = crate::trigger::variables::name_of(first, 5307)?;
    crate::level_variables::write_variable(
        game.state,
        5307,
        name,
        crate::level_variables::VariableValue::Number(gun),
    );
    Ok(())
}

/// The direction a positive, negative or zero target gives case 91's
/// `act_movex` and case 92's `act_movey`: `B>0?1:B<0?-1:0`.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:2173–2175
const DIRECTIONS: (f64, f64, f64) = (1.0, -1.0, 0.0);

/// `B>0?1:B<0?-1:0` of a target, compared as a number.
fn direction(value: &TargetValue) -> f64 {
    let (forward, backward, still) = DIRECTIONS;
    let number = value.to_number();
    if number > 0.0 {
        return forward;
    }
    if number < 0.0 {
        return backward;
    }
    still
}

/// Cases 91 and 92: character A walks right (B above 0), left (below
/// 0) or not (`act_movex`), or up and down (`act_movey`), as its input
/// would ask; a character that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2160–2193
pub(crate) fn set_walk(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let lines = if case == HORIZONTAL_WALK {
        (2161, 2162, 2172)
    } else {
        (2178, 2179, 2189)
    };
    let first = parse_integer(game.level, action, Side::First, lines.0)?;
    let second = parse_integer(game.level, action, Side::Second, lines.1)?;
    let target = character_mut(game, &first, lines.2)?;
    let walk = direction(&second);
    if case == HORIZONTAL_WALK {
        target.act_movex = walk;
    } else {
        target.act_movey = walk;
    }
    Ok(())
}

/// The case that sets `act_movex`; 92 sets `act_movey`.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2160–2160
const HORIZONTAL_WALK: u32 = 91;

/// The target that makes case 93's character fire, `B===1`.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2203–2203
const FIRING: f64 = 1.0;

/// Case 93: character A holds its fire button (`act_fire`) where B is
/// strictly the number 1, as its input would; a character that does not
/// exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2194–2204
pub(crate) fn set_fire(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2195)?;
    let second = parse_integer(game.level, action, Side::Second, 2196)?;
    let is_firing = matches!(second, TargetValue::Number(number) if number == FIRING);
    character_mut(game, &first, 2203)?.act_fire = is_firing;
    Ok(())
}

/// Case 61: character A, in play, moves `parseFloat(B)` times as fast:
/// its `tox` and `toy`, and the speeds of the atoms it owns (`aof==A`,
/// compared loosely). Both targets are converted and written back; a
/// character that does not exist throws. The loop index is the global
/// `i4`; the stores into the atom arrays are keyed stores of their own
/// ([`crate::double_elements::ElementStoreSites`]).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1656–1689
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
pub(crate) fn scale_speed(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1658)?;
    let factor = crate::trigger::target::parse_number(game.level, action, Side::Second, 1659)?;
    let target = character_mut(game, &first, 1662)?;
    if !target.io {
        return Ok(());
    }
    target.tox *= factor;
    target.toy *= factor;
    let owner = first.to_number();
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.atotal {
        let owns = crate::atom::element(&game.world.atoms.aof, game.state.i4)
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
            == owner;
        if owns {
            scale_atom_speed(game, factor, (1683, 1684))?;
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}

/// `atox[i4]*=factor` and `atoy[i4]*=factor` by the keyed stores at
/// `sites`.
fn scale_atom_speed(game: &mut Game, factor: f64, sites: (u32, u32)) -> Result<(), Stop> {
    let at = crate::atom::slot(game.state.i4).ok_or(Stop::Untranslated(sites.0))?;
    let stores = &mut game.state.element_store_sites;
    let atoms = &mut game.world.atoms;
    for (list, site) in [(&mut atoms.atox, sites.0), (&mut atoms.atoy, sites.1)] {
        let element = list.get_mut(at).ok_or(Stop::Untranslated(site))?;
        let scaled = *element * factor;
        stores.store(site, element, scaled);
    }
    Ok(())
}

/// Case 72: every character in play inside region A moves `parseFloat(B)`
/// times as fast, as case 61 does to one: the speeds of the atoms it owns
/// (`aof==idd`), then its `tox` and `toy`. Both targets are converted and
/// written back; the factor is the `let` local `u`. The loop index is the
/// global `$Осрcр`, the character goes to the global `mcc`; a region
/// that does not exist throws at the first character in play.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1915–1972
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
pub(crate) fn scale_speed_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1917)?;
    let factor = crate::trigger::target::parse_number(game.level, action, Side::Second, 1918)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, 1923)?.clone();
        if current.io {
            let place = region(game, &first, 1924)?;
            if is_inside(
                current.position_horizontal,
                current.position_vertical,
                &place,
            ) {
                let at = crate::atom::slot(game.state.action_loop_index)
                    .ok_or(Stop::Untranslated(1929))?;
                game.state.mcc = Some(crate::contact::Subject::Character(at));
                game.state.i4 = 0.0;
                while game.state.i4 < game.state.atotal {
                    let owns = crate::atom::element(&game.world.atoms.aof, game.state.i4)
                        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
                        == current.idd;
                    if owns {
                        scale_atom_speed(game, factor, (1956, 1957))?;
                    }
                    game.state.i4 += 1.0;
                }
                let moved = looped(game.state, &mut game.world.mens, 1967)?;
                moved.tox *= factor;
                moved.toy *= factor;
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// Case 94: character A aims at a random point of region B, `tarx` and
/// `tary` each from one draw. A region that does not exist throws before
/// the draw, a character after it.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2205–2212
pub(crate) fn aim_into_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2206)?;
    let second = parse_integer(game.level, action, Side::Second, 2207)?;
    let place = region(game, &second, 2210)?;
    let draw = game.state.random().ok_or(Stop::Untranslated(2210))?;
    let horizontal = place.position_horizontal + place.width * draw;
    character_mut(game, &first, 2210)?.tarx = horizontal;
    let place = region(game, &second, 2211)?;
    let draw = game.state.random().ok_or(Stop::Untranslated(2211))?;
    let vertical = place.position_vertical + place.height * draw;
    character_mut(game, &first, 2211)?.tary = vertical;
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

/// `death_cam` when no character is followed.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:538–538
const NO_DEATH_CAM: f64 = -1.0;

/// The height of a fallen character's toe above where it lands.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:530–530
const TOE_HEIGHT: f64 = 40.0;

/// The share of its speed and stability a teleported character keeps in
/// single player.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:559–568
const KEPT: f64 = 0.9;

/// The share of 1 a teleported character's speed and stability take in
/// single player.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:566–568
const EASED: f64 = 0.1;

/// Case 14: character A, alive, moves to the middle of region B (in
/// single player standing on it: its crouch height is added), with every
/// atom it owns, by the globals `u` and `v`; the local player's camera
/// follows. In single player its speed and stability ease toward 1. The
/// global `mcc` holds it and `i4` is the atom loop's index.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:499–572
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn teleport(game: &mut Game, action: Action) -> Result<(), Stop> {
    let is_single_player = !game.state.mp_mode && !game.state.force_custom_map;
    let first = parse_integer(game.level, action, Side::First, 504)?;
    let second = parse_integer(game.level, action, Side::Second, 505)?;
    if !character(game, &first, 508)?.io {
        return Ok(());
    }
    let at = first.slot().ok_or(Stop::Thrown(511))?;
    game.state.mcc = Some(Subject::Character(at));
    let moved = character(game, &first, 512)?;
    if moved.hea > 0.0 {
        let place = region(game, &second, 514)?;
        let target_horizontal = place.position_horizontal + place.width / 2.0;
        let mut target_vertical = place.position_vertical + place.height / 2.0;
        if is_single_player {
            target_vertical += 0.0 + moved.sit * game.state.sitmax * moved.scale;
        }
        if moved.stability > 0.0 {
            game.state.horizontal_contact = target_horizontal - moved.position_horizontal;
            game.state.vertical_contact = target_vertical - moved.position_vertical;
        } else {
            let toe_horizontal = element(&game.world.atoms.ax, moved.b_toe)
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
            let toe_vertical = element(&game.world.atoms.ay, moved.b_toe)
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
            game.state.horizontal_contact = target_horizontal - toe_horizontal;
            game.state.vertical_contact = target_vertical - TOE_HEIGHT * moved.scale - toe_vertical;
        }
        let target = character_mut(game, &first, 533)?;
        target.position_horizontal = target_horizontal;
        target.position_vertical = target_vertical;
        if first.to_number() == game.state.mp_myid {
            if game.state.death_cam != NO_DEATH_CAM || !game.state.mp_spectator {
                game.state.game_horizontal += game.state.horizontal_contact;
                game.state.game_vertical += game.state.vertical_contact;
                let view = (game.state.game_horizontal, game.state.game_vertical);
                game.events.push(Event::MoveView(view.0, view.1));
                game.events.push(Event::ClearViewInterpolation);
            }
        }
        move_owned_atoms(game, first.to_number(), is_single_player)?;
        if is_single_player {
            let target = character_mut(game, &first, 566)?;
            target.tox = target.tox * KEPT + 1.0 * EASED;
            target.toy = target.toy * KEPT + 1.0 * EASED;
            target.stability = target.stability * KEPT + 1.0 * EASED;
        }
    }
    Ok(())
}

/// Each atom whose owner is `owner` moves by `u` and `v`, its last
/// position too; in single player its speed keeps 0.9. The loop index is
/// the global `i4`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:548–562
#[expect(
    clippy::float_cmp,
    reason = "The original compares loosely, as numbers"
)]
fn move_owned_atoms(game: &mut Game, owner: f64, is_single_player: bool) -> Result<(), Stop> {
    let (horizontal, vertical) = (game.state.horizontal_contact, game.state.vertical_contact);
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.atotal {
        let atom = game.state.i4;
        if element(&game.world.atoms.aof, atom).unwrap_or(crate::script_value::UNDEFINED_NUMBER)
            == owner
        {
            let at = slot(atom).ok_or(Stop::Untranslated(551))?;
            let stores = &mut game.state.element_store_sites;
            let atoms = &mut game.world.atoms;
            for (list, offset, line) in [
                (&mut atoms.ax, horizontal, 551),
                (&mut atoms.ay, vertical, 552),
                (&mut atoms.lax, horizontal, 554),
                (&mut atoms.lay, vertical, 555),
            ] {
                let element = list.get_mut(at).ok_or(Stop::Untranslated(line))?;
                let moved = *element + offset;
                stores.store(line, element, moved);
            }
            if is_single_player {
                for (list, line) in [(&mut atoms.atox, 559), (&mut atoms.atoy, 560)] {
                    let element = list.get_mut(at).ok_or(Stop::Untranslated(line))?;
                    let slowed = *element * KEPT;
                    stores.store(line, element, slowed);
                }
            }
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}

/// The health at or above which a healed character stops dying, `$еHApT`
/// (30 where it is declared; no script writes it again).
///
/// Original: `$еHApT`, game/scripts/frame2.js:4044–4044
const DYING_RECOVERY_HEALTH: f64 = 30.0;

/// `mc.hea=Math.min(mc.hea+amount,mc.hmax)`, then a gain above 0 that
/// brings it to [`DYING_RECOVERY_HEALTH`] or more ends its dying (cases
/// 254 and 255, actions.js:3415–3419 and 3431–3435).
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn heal_living(target: &mut Player, amount: f64) {
    target.hea = crate::contact::js_min(target.hea + amount, target.hmax);
    if amount > 0.0 {
        if target.hea >= DYING_RECOVERY_HEALTH {
            target.dying = false;
        }
    }
}

/// Whether case 254 or 255 heals `target`: in play, alive and below its
/// most health.
fn is_healable(target: &Player) -> bool {
    target.io && target.hea > 0.0 && target.hea < target.hmax
}

/// Case 254: the character that started the trigger,
/// `trigger_player_initiator`, gains `parseFloat(A)` health as case 255
/// does; one that cannot be healed skips the rest of the trigger. A
/// starter that does not exist throws where `io` is read.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3409–3424
pub(crate) fn heal_starter(
    game: &mut Game,
    runner: &mut crate::trigger::Runner,
    action: Action,
) -> Result<(), Stop> {
    let at = slot(game.state.trigger_player_initiator)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(3412))?;
    let target = game.world.mens.get(at).ok_or(Stop::Thrown(3412))?;
    if is_healable(target) {
        let amount =
            crate::trigger::target::read(game.level, action, Side::First, 3414)?.parse_float();
        let target = game.world.mens.get_mut(at).ok_or(Stop::Thrown(3415))?;
        heal_living(target, amount);
    } else {
        crate::trigger::variables::skip_rest(game, action, runner, 3422)?;
    }
    Ok(())
}

/// Case 255: character A, in play, alive and below its most health,
/// gains `parseFloat(B)` health up to `hmax`; a gain above 0 that brings
/// it to 30 or more ends its dying (`dying`). A is converted and not
/// written back. A character that does not exist throws where `io` is
/// read.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3425–3440
pub(crate) fn heal(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first =
        crate::trigger::target::read(game.level, action, Side::First, 3427)?.parse_integer();
    let at = first
        .slot()
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(3428))?;
    let target = game.world.mens.get(at).ok_or(Stop::Thrown(3428))?;
    if is_healable(target) {
        let amount =
            crate::trigger::target::read(game.level, action, Side::Second, 3430)?.parse_float();
        let target = game.world.mens.get_mut(at).ok_or(Stop::Thrown(3431))?;
        heal_living(target, amount);
    }
    Ok(())
}

/// Case 312: character `$eАеА0(A)`'s weapon in hand `curwea` becomes
/// `$eАеА0(B)`, as it is: no gun is taken or let go. Then its psi blade is
/// redrawn ([`crate::weapon::redraw_psi`]). Neither target is written
/// back; A is converted at each read. A character that does not exist
/// throws at the write.
///
/// # Quirk
/// A second `case 312` (actions.js:5330–5345) follows in the same
/// `switch`; the first label matches, so it never runs.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4035–4041
pub(crate) fn set_weapon_in_hand(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 4037)?.parse_integer();
    let weapon = read(game.level, action, Side::Second, 4037)?
        .parse_integer()
        .to_number();
    first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(4037))?
        .curwea = weapon;
    let index = read(game.level, action, Side::First, 4039)?
        .parse_integer()
        .to_number();
    crate::weapon::redraw_psi(game.state, game.world, game.events, index)
        .ok_or(Stop::Untranslated(4039))
}
