//! Actions on characters and vehicles: health, damage in a region,
//! hunting, bot actions and teams.
use crate::atom::{element, slot};
use crate::contact::{Event, Hit, Player, State, Subject};
use crate::last_shot_by_gun::LastShotByGun;
use crate::region::Region;
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
use crate::trigger::{Action, Game, Stop, may_set_health};

/// `lastshot` of a character a region hurts: the body, `body`.
const BODY: f64 = 3.0;

/// `lastshotbygun` of a character a region hurts, `no_gun`.
const NO_GUN: f64 = -16.0;

/// `hunt` of a character that hunts nobody.
const NOBODY: f64 = -1.0;

/// `mens[v]`, copied.
fn character(game: &Game, value: &TargetValue, line: Site) -> Result<Player, Stop> {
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
    line: Site,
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
    line: Site,
) -> Result<&'world mut Player, Stop> {
    slot(state.action_loop_index)
        .and_then(|at| mens.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `regions[v]`, copied.
pub(crate) fn region(game: &Game, value: &TargetValue, line: Site) -> Result<Region, Stop> {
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
pub(crate) fn scale_vehicle_health(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::ScaleVehicleHealth1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::ScaleVehicleHealth2)?;
    let vehicle = first
        .slot()
        .and_then(|at| game.world.vehicles.get_mut(at))
        .ok_or(Stop::Thrown(Site::ScaleVehicleHealth3))?;
    vehicle.hea = vehicle.hea / vehicle.hmax * 100.0 * second.to_number();
    Ok(())
}

/// Case 4: character A's health becomes B percent of its maximum, unless
/// it is dead or the match forces the health.
pub(crate) fn set_health_percent(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetHealthPercent1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetHealthPercent2)?;
    if !may_set_health(game.state) {
        return Ok(());
    }
    let target = character_mut(game, &first, Site::SetHealthPercent4)?;
    if !target.dead {
        target.hea = target.hmax / 100.0 * second.to_number();
    }
    Ok(())
}

/// Case 6: every character standing in region B loses A health, its
/// last hit the body; only the local player, or characters that are not
/// players, in a match. A character down on the floor is tested by its
/// toe and keeps its `lastshotbygun`. The loop index is the global
/// `action_loop_index`.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn damage_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::DamageInRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::DamageInRegion2)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let index = game.state.action_loop_index;
        let current = looped(game.state, &mut game.world.mens, Site::DamageInRegion3)?.clone();
        if current.io {
            let (horizontal, vertical, is_standing) = standing_point(game, &current);
            let line = if is_standing {
                Site::DamageInRegion4
            } else {
                Site::DamageInRegion5
            };
            let place = region(game, &second, line)?;
            if is_inside(horizontal, vertical, &place) {
                let may_hurt =
                    !game.state.mp_mode || game.state.mp_myid == index || !current.isplayer;
                if may_hurt {
                    let target = looped(game.state, &mut game.world.mens, Site::DamageInRegion6)?;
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

/// Case 11: every character in play of another team than character A
/// that stands in region B dies, its health 0. A character down on the
/// floor is tested by its toe. The loop index is the global
/// `action_loop_index`; a character A or a region B that does not exist
/// throws in the loop.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn kill_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::KillInRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::KillInRegion2)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, Site::KillInRegion3)?.clone();
        if current.io {
            let other = character(game, &first, Site::KillInRegion4)?;
            if current.team != other.team {
                let (horizontal, vertical, is_standing) = standing_point(game, &current);
                let (test_line, write_line) = if is_standing {
                    (Site::KillInRegion5, Site::KillInRegion6)
                } else {
                    (Site::KillInRegion7, Site::KillInRegion8)
                };
                let place = region(game, &second, test_line)?;
                if is_inside(horizontal, vertical, &place) {
                    looped(game.state, &mut game.world.mens, write_line)?.hea = 0.0;
                }
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// Case 512: as case 11 with character A `to_int` of variable A and
/// region `to_int(B)`, the runner's locals floored in place.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn kill_in_region_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let value = crate::trigger::variables::variable_of(game, first, Site::KillInRegionByVariable1)?;
    let first = TargetValue::Number(pb2_js_number::js_floor(
        value.to_number(&game.state.level_variables.arrays),
    ));
    let second = TargetValue::Number(pb2_js_number::js_floor(second.to_number()));
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(
            game.state,
            &mut game.world.mens,
            Site::KillInRegionByVariable2,
        )?
        .clone();
        if current.io {
            let other = character(game, &first, Site::KillInRegionByVariable3)?;
            if current.team != other.team {
                let (horizontal, vertical, is_standing) = standing_point(game, &current);
                let (test_line, write_line) = if is_standing {
                    (Site::KillInRegionByVariable4, Site::KillInRegionByVariable5)
                } else {
                    (Site::KillInRegionByVariable6, Site::KillInRegionByVariable7)
                };
                let place = region(game, &second, test_line)?;
                if is_inside(horizontal, vertical, &place) {
                    looped(game.state, &mut game.world.mens, write_line)?.hea = 0.0;
                }
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// Case 505: character `to_int(A)` joins team `to_int` of variable B, as
/// case 507 with the targets the other way round.
pub(crate) fn set_team_from_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let index = pb2_js_number::js_floor(targets.0.to_number());
    let arrays = &game.state.level_variables.arrays;
    let team = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, &targets.1, Site::SetTeamFromVariable1)?
            .to_number(arrays),
    );
    join_team(
        game,
        (index, team),
        [
            Site::SetTeamFromVariable2,
            Site::SetTeamFromVariable3,
            Site::SetTeamFromVariable4,
            Site::SetTeamFromVariable5,
            Site::SetTeamFromVariable6,
        ],
    )
}

/// Case 256: as case 255, with the gain variable B as it is, the
/// runner's `var` local `parsed_number`: `hea+value` adds a number, joins
/// a text or an array's text to the health's text, and gives NaN for
/// `undefined`; `Math.min` reads the result as a number, and the gain is
/// compared with 0 as a number. A is converted and not written back.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn heal_by_variable_value(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::HealByVariableValue1)?.parse_integer();
    let at = first
        .slot()
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::HealByVariableValue2))?;
    let target = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::HealByVariableValue2))?;
    if is_healable(target) {
        let value = crate::trigger::variables::variable_at(
            game,
            action,
            Side::Second,
            Site::HealByVariableValue3,
        )?;
        let arrays = &game.state.level_variables.arrays;
        let health = game
            .world
            .mens
            .get(at)
            .ok_or(Stop::Thrown(Site::HealByVariableValue4))?
            .hea;
        let total = match &value {
            crate::level_variables::VariableValue::Number(number) => health + number,
            crate::level_variables::VariableValue::Undefined => health + value.to_number(arrays),
            crate::level_variables::VariableValue::Text(_)
            | crate::level_variables::VariableValue::Array(_)
            | crate::level_variables::VariableValue::Object(_)
            | crate::level_variables::VariableValue::Inherited(_) => {
                let mut joined = crate::number_text::number_to_string(health);
                joined.push_str(&value.to_text(arrays));
                crate::script_value::string_to_number(&joined)
            }
        };
        let gain = value.to_number(arrays);
        let target = game
            .world
            .mens
            .get_mut(at)
            .ok_or(Stop::Thrown(Site::HealByVariableValue4))?;
        target.hea = crate::contact::js_min(total, target.hmax);
        if gain > 0.0 {
            if target.hea >= DYING_RECOVERY_HEALTH {
                target.dying = false;
            }
        }
    }
    Ok(())
}

/// `value==target` for a number against a target: a text compares as its
/// number, `undefined` and a method never equal.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
fn loosely_equals_target(value: f64, target: &TargetValue) -> bool {
    match target {
        TargetValue::Number(number) => value == *number,
        TargetValue::Text(text) => value == crate::script_value::string_to_number(text),
        TargetValue::Undefined | TargetValue::Method => false,
    }
}

/// The weapon in hand a gun gives case 485.
const NO_WEAPON: f64 = -1.0;

/// Case 485: each gun in play, held by A (loosely, A as it is) and not
/// a vehicle's, of weapon `to_int(B)` becomes the weapon in hand `curwea`
/// of character A, where it is not already, and the local player
/// `mp_myid` changes gun (`changed_gun`); then where `to_int(B)` is -1,
/// character `to_int(A)` holds nothing and its psi blade is redrawn. The
/// runner's `var` locals `gun_index_485` and `gun_485` hold the loop. A
/// character that does not exist throws where its weapon is read.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons and nested tests"
)]
pub(crate) fn hold_gun_of_weapon(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    sites: [Site; 5],
) -> Result<(), Stop> {
    let (first, second) = targets;
    let [loop_line, holder_line, change_line, none_line, redraw_line] = sites;
    let mut gun_index = 0.0;
    while gun_index < game.state.gunstotal {
        let gun = slot(gun_index)
            .and_then(|at| game.world.guns.get(at))
            .ok_or(Stop::Thrown(loop_line))?;
        if gun.io {
            if loosely_equals_target(gun.picken_by, first) && !gun.forcars {
                if gun.wep == pb2_js_number::js_floor(second.to_number()) {
                    let holder = first
                        .slot()
                        .and_then(|at| game.world.mens.get_mut(at))
                        .ok_or(Stop::Thrown(holder_line))?;
                    if holder.curwea != gun_index {
                        holder.curwea = gun_index;
                        let local = game.state.mp_myid;
                        crate::weapon::changed_gun(game.state, game.world, game.events, local)
                            .ok_or(Stop::Untranslated(change_line))?;
                    }
                }
            }
        }
        gun_index += 1.0;
    }
    let weapon = pb2_js_number::js_floor(second.to_number());
    if weapon == NO_WEAPON {
        let index = pb2_js_number::js_floor(first.to_number());
        slot(index)
            .and_then(|at| game.world.mens.get_mut(at))
            .ok_or(Stop::Thrown(none_line))?
            .curwea = weapon;
        crate::weapon::redraw_psi(game.state, game.world, game.events, index)
            .ok_or(Stop::Untranslated(redraw_line))?;
    }
    Ok(())
}

/// The lines of case 485.
pub(crate) const HOLD_GUN_LINES: [Site; 5] = [
    Site::HoldGunOfWeapon1,
    Site::HoldGunOfWeapon2,
    Site::HoldGunOfWeapon3,
    Site::HoldGunOfWeapon4,
    Site::HoldGunOfWeapon5,
];

/// Case 551: case 485 with A the runner's local `target_a` set to
/// `to_int` of variable A first, a number.
pub(crate) fn hold_gun_of_weapon_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let value =
        crate::trigger::variables::variable_of(game, &targets.0, Site::HoldGunOfWeaponByVariable1)?;
    let first = TargetValue::Number(pb2_js_number::js_floor(
        value.to_number(&game.state.level_variables.arrays),
    ));
    hold_gun_of_weapon(
        game,
        &(first, targets.1.clone()),
        [
            Site::HoldGunOfWeaponByVariable2,
            Site::HoldGunOfWeaponByVariable3,
            Site::HoldGunOfWeaponByVariable4,
            Site::HoldGunOfWeaponByVariable5,
            Site::HoldGunOfWeaponByVariable6,
        ],
    )
}

/// Case 57: every character in play standing in region B has its vertical
/// speed `toy` doubled and turned, `*=-2`; one down on the floor is tested
/// by its toe. Both targets are converted and written back; the loop
/// index is the global `action_loop_index`.
pub(crate) fn bounce_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    parse_integer(game.level, action, Side::First, Site::BounceInRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::BounceInRegion2)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, Site::BounceInRegion3)?.clone();
        if current.io {
            let (horizontal, vertical, is_standing) = standing_point(game, &current);
            let (test_line, write_line) = if is_standing {
                (Site::BounceInRegion4, Site::BounceInRegion5)
            } else {
                (Site::BounceInRegion6, Site::BounceInRegion7)
            };
            let place = region(game, &second, test_line)?;
            if is_inside(horizontal, vertical, &place) {
                looped(game.state, &mut game.world.mens, write_line)?.toy *= BOUNCE;
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// The factor case 57 multiplies the vertical speed by.
const BOUNCE: f64 = -2.0;

/// Case 506: case 505 with the character `to_int` of variable A and the
/// team `to_int` of variable B.
pub(crate) fn set_team_from_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, &targets.0, Site::SetTeamFromVariables1)?
            .to_number(arrays),
    );
    let arrays = &game.state.level_variables.arrays;
    let team = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, &targets.1, Site::SetTeamFromVariables2)?
            .to_number(arrays),
    );
    join_team(
        game,
        (index, team),
        [
            Site::SetTeamFromVariables3,
            Site::SetTeamFromVariables4,
            Site::SetTeamFromVariables5,
            Site::SetTeamFromVariables6,
            Site::SetTeamFromVariables7,
        ],
    )
}

/// `mens[index].team=team`, its character properties again, spawned at
/// once, and the team color of every character in play by the global
/// `i4`: the body of cases 505 and 506. A character that does not exist
/// throws where its team is written.
fn join_team(game: &mut Game, (index, team): (f64, f64), sites: [Site; 5]) -> Result<(), Stop> {
    let [write_line, props_line, spawn_line, loop_line, color_line] = sites;
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(write_line))?;
    game.world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(write_line))?
        .team = team;
    respawn_on_team(game, at, (props_line, spawn_line))?;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.playerstotal {
        let index = game.state.i4;
        let listed = slot(index)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(loop_line))?;
        if listed.io {
            crate::spawn::update_team_color(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(color_line))?;
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}

/// Case 316: variable A becomes 0 where there is no killer
/// (`trigger_player_killer` strictly -1), else 1 where the killer is
/// dying and 0 where not. A killer that does not exist throws.
pub(crate) fn read_killer_dying(game: &mut Game, action: Action) -> Result<(), Stop> {
    let killer = game.state.trigger_player_killer;
    let value = if killer == NO_KILLER {
        0.0
    } else {
        let dying = slot(killer)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(Site::ReadKillerDying))?
            .dying;
        f64::from(u8::from(dying))
    };
    crate::trigger::variables::set_first(
        game,
        action,
        crate::level_variables::VariableValue::Number(value),
        Site::ReadKillerDying,
    )
}

/// `trigger_player_killer` with no killer.
const NO_KILLER: f64 = -1.0;

/// Case 317: the character that started the trigger,
/// `trigger_player_initiator`, joins team B: its character properties
/// again, spawned at once, and the team color of every character in play
/// by the global `i4`. B is converted and written back; a starter that
/// does not exist throws where its team is written, a team that is no
/// number is not translated.
pub(crate) fn set_starter_team(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, Site::SetStarterTeam1)?;
    let index = game.state.trigger_player_initiator;
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::SetStarterTeam2))?;
    let team = second.to_held_number(Site::SetStarterTeam2)?;
    game.world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::SetStarterTeam2))?
        .team = team;
    respawn_on_team(game, at, (Site::SetStarterTeam3, Site::SetStarterTeam4))?;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.playerstotal {
        let index = game.state.i4;
        let listed = slot(index)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(Site::SetStarterTeam5))?;
        if listed.io {
            crate::spawn::update_team_color(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(Site::SetStarterTeam6))?;
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}

/// Case 511: the runner's locals become `to_int` of variables A and B;
/// unless the match forces the health, character A, not dead, has B
/// percent of its most health. A character that does not exist throws
/// where `dead` is read.
pub(crate) fn set_health_percent_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(
            game,
            &targets.0,
            Site::SetHealthPercentByVariables1,
        )?
        .to_number(arrays),
    );
    let arrays = &game.state.level_variables.arrays;
    let percent = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(
            game,
            &targets.1,
            Site::SetHealthPercentByVariables2,
        )?
        .to_number(arrays),
    );
    if !may_set_health(game.state) {
        return Ok(());
    }
    let target = slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetHealthPercentByVariables4))?;
    if !target.dead {
        target.hea = target.hmax / 100.0 * percent;
    }
    Ok(())
}

/// Case 23: character A's health becomes B.
pub(crate) fn set_health(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetHealth1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetHealth2)?;
    character_mut(game, &first, Site::SetHealth3)?;
    let health = second.to_held_number(Site::SetHealth3)?;
    character_mut(game, &first, Site::SetHealth3)?.hea = health;
    Ok(())
}

/// Case 29: every character of another team than character A that
/// stands in region B and hunts nobody hunts A. The loop index is the
/// global `action_loop_index`.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn hunt_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::HuntInRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::HuntInRegion2)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, Site::HuntInRegion3)?.clone();
        if current.io {
            let hunted = character(game, &first, Site::HuntInRegion4)?;
            if current.team != hunted.team {
                let (horizontal, vertical, is_standing) = standing_point(game, &current);
                let line = if is_standing {
                    Site::HuntInRegion5
                } else {
                    Site::HuntInRegion6
                };
                let place = region(game, &second, line)?;
                if is_inside(horizontal, vertical, &place) {
                    let hunts_nobody = current.hunt == NOBODY;
                    if hunts_nobody {
                        let hunt = first.to_held_number(Site::HuntInRegion7)?;
                        looped(game.state, &mut game.world.mens, Site::HuntInRegion7)?.hunt = hunt;
                    }
                }
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// Case 32: character A's bot action becomes B.
pub(crate) fn set_bot_action(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetBotAction1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetBotAction2)?;
    character_mut(game, &first, Site::SetBotAction3)?;
    let botaction = second.to_held_number(Site::SetBotAction3)?;
    character_mut(game, &first, Site::SetBotAction3)?.botaction = botaction;
    Ok(())
}

/// Case 33: character A joins team B: its character properties again,
/// spawned at once, and every character's team color. The loop index
/// `i4` is a local of the case.
pub(crate) fn set_team(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetTeam1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetTeam2)?;
    if character(game, &first, Site::SetTeam3)?.io {
        let team = second.to_held_number(Site::SetTeam4)?;
        character_mut(game, &first, Site::SetTeam4)?.team = team;
        let at = first.slot().ok_or(Stop::Thrown(Site::SetTeam5))?;
        respawn_on_team(game, at, (Site::SetTeam5, Site::SetTeam6))?;
        let mut index = 0.0;
        while index < game.state.playerstotal {
            let listed = slot(index)
                .and_then(|at| game.world.mens.get(at))
                .ok_or(Stop::Thrown(Site::SetTeam7))?;
            if listed.io {
                crate::spawn::update_team_color(game.state, game.world, game.events, index)
                    .ok_or(Stop::Untranslated(Site::SetTeam8))?;
            }
            index += 1.0;
        }
    }
    Ok(())
}

/// `update_char_props(mens[at])` and `spawn_player_immediately(mens[at])`
/// of a character that changed team, the lines `lines` of the case.
fn respawn_on_team(game: &mut Game, at: usize, lines: (Site, Site)) -> Result<(), Stop> {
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

/// Case 507: the character variable A names, floored, joins team
/// `Math.floor(B)`: its character properties again, spawned at once, and
/// the team color of every character in play, as case 33 but on any
/// character and with the global loop index `i4`. A and B are the
/// runner's locals, which it writes back floored for the case's later
/// reads (here `index` and `team`); a character that does not exist
/// throws where its team is written.
pub(crate) fn set_team_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, &targets.0, Site::SetTeamByVariable1)?
            .to_number(arrays),
    );
    let team = pb2_js_number::js_floor(targets.1.to_number());
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::SetTeamByVariable2))?;
    game.world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::SetTeamByVariable2))?
        .team = team;
    respawn_on_team(
        game,
        at,
        (Site::SetTeamByVariable3, Site::SetTeamByVariable4),
    )?;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.playerstotal {
        let index = game.state.i4;
        let listed = slot(index)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(Site::SetTeamByVariable5))?;
        if listed.io {
            crate::spawn::update_team_color(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(Site::SetTeamByVariable6))?;
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}

/// Case 451: character A's sword swing time `sword_life` becomes
/// `Number` (the runner's `parseFloat`) of variable B. A and B are the
/// values the runner read before the `switch`, A not converted, so a text
/// that is not an index names no character and throws.
pub(crate) fn set_sword_life(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let life = crate::trigger::variables::variable_of(game, second, Site::SetSwordLife)?
        .parse_float(arrays);
    first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetSwordLife))?
        .sword_life = life;
    Ok(())
}

/// Case 521: the character variable A names, floored, takes the
/// mobility `Number` (`parseFloat`) of variable B. A and B are the
/// runner's locals, which it writes back converted for the case's later
/// read; a character that does not exist throws.
pub(crate) fn set_mobility_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, first, Site::SetMobilityByVariables1)?
            .to_number(arrays),
    );
    let arrays = &game.state.level_variables.arrays;
    let mobility =
        crate::trigger::variables::variable_of(game, second, Site::SetMobilityByVariables2)?
            .parse_float(arrays);
    slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetMobilityByVariables3))?
        .mobility = mobility;
    Ok(())
}

/// Case 97: character A hunts character B, its `hunt` taking B's `idd`,
/// where B is an index from 0 up to `playerstotal`; both are converted
/// and written back. A character A that does not exist throws.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn set_hunt(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetHunt1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetHunt2)?;
    let target = second.to_number();
    if target >= 0.0 {
        if target < game.state.playerstotal {
            let idd = second
                .slot()
                .and_then(|at| game.world.mens.get(at))
                .ok_or(Stop::Thrown(Site::SetHunt3))?
                .idd;
            character_mut(game, &first, Site::SetHunt3)?.hunt = idd;
        }
    }
    Ok(())
}

/// Case 375: character A's `stability` becomes `Number` (`parseFloat`)
/// of variable B. A and B are the values the runner read before the
/// `switch`, A not converted; a character that does not exist throws.
pub(crate) fn set_stability_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let value = crate::trigger::variables::variable_of(game, second, Site::SetStabilityByVariable)?
        .parse_float(arrays);
    first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetStabilityByVariable))?
        .stability = value;
    Ok(())
}

/// Case 541: the character variable A names, floored, takes the jump
/// scale `jump_scale` `Number` (`parseFloat`) of variable B, through
/// the runner's `var` local `mc`. A and B are the runner's locals,
/// written back converted; a character that does not exist throws.
pub(crate) fn set_jump_scale_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, first, Site::SetJumpScaleByVariables1)?
            .to_number(arrays),
    );
    let arrays = &game.state.level_variables.arrays;
    let scale =
        crate::trigger::variables::variable_of(game, second, Site::SetJumpScaleByVariables2)?
            .parse_float(arrays);
    *mc = crate::trigger::RunnerClip::character(game.world, slot(index));
    slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetJumpScaleByVariables3))?
        .jump_scale = scale;
    Ok(())
}

/// Case 145: variable A takes how many characters in play and alive have
/// their toe atom strictly inside region B, the global
/// `action_loop_index` the loop index and the runner's `var` local `c`
/// the count. B is converted and written back; a region that does not
/// exist throws at the first character in play and alive.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn count_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, Site::CountInRegion1)?;
    let mut count = 0.0;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, Site::CountInRegion2)?.clone();
        if current.io {
            if current.hea > 0.0 {
                let toe = crate::atom::id_number(current.b_toe);
                let horizontal = element(&game.world.atoms.ax, toe)
                    .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
                let place = region(game, &second, Site::CountInRegion3)?;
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
        Site::CountInRegion4,
    )
}

/// Case 484: variable A takes the gun in hand `curwea` of character
/// `Math.floor(A)`, A naming both. A is the value the runner read before
/// the `switch`; a character that does not exist throws.
pub(crate) fn store_gun_in_hand(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, _) = targets;
    let index = pb2_js_number::js_floor(first.to_number());
    let gun = slot(index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::StoreGunInHand))?
        .curwea;
    let name = crate::trigger::variables::name_of(first, Site::StoreGunInHand)?;
    crate::level_variables::write_variable(
        game.state,
        Site::StoreGunInHand,
        name,
        crate::level_variables::VariableValue::Number(gun),
    );
    Ok(())
}

/// The direction a positive, negative or zero target gives case 91's
/// `act_movex` and case 92's `act_movey`: `B>0?1:B<0?-1:0`.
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
pub(crate) fn set_walk(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let lines = if case == HORIZONTAL_WALK {
        (Site::SetWalk1, Site::SetWalk2, Site::SetWalk3)
    } else {
        (Site::SetWalk4, Site::SetWalk5, Site::SetWalk6)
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
const HORIZONTAL_WALK: u32 = 91;

/// The target that makes case 93's character fire, `B===1`.
const FIRING: f64 = 1.0;

/// Case 93: character A holds its fire button (`act_fire`) where B is
/// strictly the number 1, as its input would; a character that does not
/// exist throws.
pub(crate) fn set_fire(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetFire1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetFire2)?;
    let is_firing = matches!(second, TargetValue::Number(number) if number == FIRING);
    character_mut(game, &first, Site::SetFire3)?.act_fire = is_firing;
    Ok(())
}

/// Case 61: character A, in play, moves `parseFloat(B)` times as fast:
/// its `tox` and `toy`, and the speeds of the atoms it owns (`aof==A`,
/// compared loosely). Both targets are converted and written back; a
/// character that does not exist throws. The loop index is the global
/// `i4`; the stores into the atom arrays are keyed stores of their own
/// ([`crate::double_elements::ElementStoreSites`]).
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
pub(crate) fn scale_speed(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::ScaleSpeed1)?;
    let factor =
        crate::trigger::target::parse_number(game.level, action, Side::Second, Site::ScaleSpeed2)?;
    let target = character_mut(game, &first, Site::ScaleSpeed3)?;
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
            scale_atom_speed(game, factor, (Site::ScaleSpeed4, Site::ScaleSpeed5))?;
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}

/// `atox[i4]*=factor` and `atoy[i4]*=factor` by the keyed stores at
/// `sites`.
fn scale_atom_speed(game: &mut Game, factor: f64, sites: (Site, Site)) -> Result<(), Stop> {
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
/// global `action_loop_index`, the character goes to the global `mcc`; a
/// region that does not exist throws at the first character in play.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
pub(crate) fn scale_speed_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::ScaleSpeedInRegion1)?;
    let factor = crate::trigger::target::parse_number(
        game.level,
        action,
        Side::Second,
        Site::ScaleSpeedInRegion2,
    )?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, Site::ScaleSpeedInRegion3)?.clone();
        if current.io {
            let place = region(game, &first, Site::ScaleSpeedInRegion4)?;
            if is_inside(
                current.position_horizontal,
                current.position_vertical,
                &place,
            ) {
                let at = crate::atom::slot(game.state.action_loop_index)
                    .ok_or(Stop::Untranslated(Site::ScaleSpeedInRegion5))?;
                game.state.mcc = Some(crate::contact::Subject::Character(at));
                game.state.i4 = 0.0;
                while game.state.i4 < game.state.atotal {
                    let owns = crate::atom::element(&game.world.atoms.aof, game.state.i4)
                        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
                        == current.idd;
                    if owns {
                        scale_atom_speed(
                            game,
                            factor,
                            (Site::ScaleSpeedInRegion6, Site::ScaleSpeedInRegion7),
                        )?;
                    }
                    game.state.i4 += 1.0;
                }
                let moved = looped(game.state, &mut game.world.mens, Site::ScaleSpeedInRegion8)?;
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
pub(crate) fn aim_into_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::AimIntoRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::AimIntoRegion2)?;
    let place = region(game, &second, Site::AimIntoRegion3)?;
    let draw = game
        .state
        .random()
        .ok_or(Stop::Untranslated(Site::AimIntoRegion3))?;
    let horizontal = place.position_horizontal + place.width * draw;
    character_mut(game, &first, Site::AimIntoRegion3)?.tarx = horizontal;
    let place = region(game, &second, Site::AimIntoRegion4)?;
    let draw = game
        .state
        .random()
        .ok_or(Stop::Untranslated(Site::AimIntoRegion4))?;
    let vertical = place.position_vertical + place.height * draw;
    character_mut(game, &first, Site::AimIntoRegion4)?.tary = vertical;
    Ok(())
}

/// Case 48: character A's health and maximum health are scaled by B
/// percent, unless it is dead or the match forces the health.
pub(crate) fn scale_health(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::ScaleHealth1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::ScaleHealth2)?;
    if !may_set_health(game.state) {
        return Ok(());
    }
    let target = character_mut(game, &first, Site::ScaleHealth4)?;
    if !target.dead {
        target.hea *= second.to_number() / 100.0;
        target.hmax *= second.to_number() / 100.0;
    }
    Ok(())
}

/// `death_cam` when no character is followed.
const NO_DEATH_CAM: f64 = -1.0;

/// The height of a fallen character's toe above where it lands.
const TOE_HEIGHT: f64 = 40.0;

/// The share of its speed and stability a teleported character keeps in
/// single player.
const KEPT: f64 = 0.9;

/// The share of 1 a teleported character's speed and stability take in
/// single player.
const EASED: f64 = 0.1;

/// Case 14: character A, alive, moves to the middle of region B (in
/// single player standing on it: its crouch height is added), with every
/// atom it owns, by the globals `u` and `v`; the local player's camera
/// follows. In single player its speed and stability ease toward 1. The
/// global `mcc` holds it and `i4` is the atom loop's index.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn teleport(game: &mut Game, action: Action) -> Result<(), Stop> {
    let is_single_player = !game.state.mp_mode && !game.state.force_custom_map;
    let first = parse_integer(game.level, action, Side::First, Site::Teleport1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::Teleport2)?;
    if !character(game, &first, Site::Teleport3)?.io {
        return Ok(());
    }
    let at = first.slot().ok_or(Stop::Thrown(Site::Teleport4))?;
    game.state.mcc = Some(Subject::Character(at));
    let moved = character(game, &first, Site::Teleport5)?;
    if moved.hea > 0.0 {
        let place = region(game, &second, Site::Teleport6)?;
        let target_horizontal = place.position_horizontal + place.width / 2.0;
        let mut target_vertical = place.position_vertical + place.height / 2.0;
        if is_single_player {
            target_vertical += 0.0
                + moved.sit
                    * game.state.sitmax
                    * moved.scale_number(&game.state.level_variables.arrays);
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
            game.state.vertical_contact = target_vertical
                - TOE_HEIGHT * moved.scale_number(&game.state.level_variables.arrays)
                - toe_vertical;
        }
        let target = character_mut(game, &first, Site::Teleport7)?;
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
            let target = character_mut(game, &first, Site::Teleport8)?;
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
            let at = slot(atom).ok_or(Stop::Untranslated(Site::MoveOwnedAtoms1))?;
            let stores = &mut game.state.element_store_sites;
            let atoms = &mut game.world.atoms;
            for (list, offset, line) in [
                (&mut atoms.ax, horizontal, Site::MoveOwnedAtoms1),
                (&mut atoms.ay, vertical, Site::MoveOwnedAtoms2),
                (&mut atoms.lax, horizontal, Site::MoveOwnedAtoms3),
                (&mut atoms.lay, vertical, Site::MoveOwnedAtoms4),
            ] {
                let element = list.get_mut(at).ok_or(Stop::Untranslated(line))?;
                let moved = *element + offset;
                stores.store(line, element, moved);
            }
            if is_single_player {
                for (list, line) in [
                    (&mut atoms.atox, Site::MoveOwnedAtoms5),
                    (&mut atoms.atoy, Site::MoveOwnedAtoms6),
                ] {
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

/// The health at or above which a healed character stops dying,
/// `dying_recovery_health` (30 where it is declared; no script writes it
/// again).
const DYING_RECOVERY_HEALTH: f64 = 30.0;

/// `mc.hea=Math.min(mc.hea+amount,mc.hmax)`, then a gain above 0 that
/// brings it to [`DYING_RECOVERY_HEALTH`] or more ends its dying (cases
/// 254 and 255).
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
pub(crate) fn heal_starter(
    game: &mut Game,
    runner: &mut crate::trigger::Runner,
    action: Action,
) -> Result<(), Stop> {
    let at = slot(game.state.trigger_player_initiator)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::HealStarter1))?;
    let target = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::HealStarter1))?;
    if is_healable(target) {
        let amount =
            crate::trigger::target::read(game.level, action, Side::First, Site::HealStarter2)?
                .parse_float();
        let target = game
            .world
            .mens
            .get_mut(at)
            .ok_or(Stop::Thrown(Site::HealStarter3))?;
        heal_living(target, amount);
    } else {
        crate::trigger::variables::skip_rest(game, action, runner, Site::HealStarter4)?;
    }
    Ok(())
}

/// Case 255: character A, in play, alive and below its most health,
/// gains `parseFloat(B)` health up to `hmax`; a gain above 0 that brings
/// it to 30 or more ends its dying (`dying`). A is converted and not
/// written back. A character that does not exist throws where `io` is
/// read.
pub(crate) fn heal(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first =
        crate::trigger::target::read(game.level, action, Side::First, Site::Heal1)?.parse_integer();
    let at = first
        .slot()
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::Heal2))?;
    let target = game.world.mens.get(at).ok_or(Stop::Thrown(Site::Heal2))?;
    if is_healable(target) {
        let amount = crate::trigger::target::read(game.level, action, Side::Second, Site::Heal3)?
            .parse_float();
        let target = game
            .world
            .mens
            .get_mut(at)
            .ok_or(Stop::Thrown(Site::Heal4))?;
        heal_living(target, amount);
    }
    Ok(())
}

/// Case 312: character `parse_integer(A)`'s weapon in hand `curwea`
/// becomes `parse_integer(B)`, as it is: no gun is taken or let go. Then
/// its psi blade is redrawn ([`crate::weapon::redraw_psi`]). Neither
/// target is written back; A is converted at each read. A character that
/// does not exist throws at the write.
///
/// # Quirk
/// A second `case 312` follows in the same `switch`; the first
/// label matches, so it never runs.
pub(crate) fn set_weapon_in_hand(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetWeaponInHand1)?.parse_integer();
    let weapon = read(game.level, action, Side::Second, Site::SetWeaponInHand1)?
        .parse_integer()
        .to_number();
    first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetWeaponInHand1))?
        .curwea = weapon;
    let index = read(game.level, action, Side::First, Site::SetWeaponInHand2)?
        .parse_integer()
        .to_number();
    crate::weapon::redraw_psi(game.state, game.world, game.events, index)
        .ok_or(Stop::Untranslated(Site::SetWeaponInHand2))
}

/// Case 520: character `Math.floor` of variable A, in play, moves
/// `Number` (the runner's `parseFloat`) of variable B times as fast, as
/// case 61 does; the character goes to the global `mcc` first. A
/// character that does not exist throws where `io` is read.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
pub(crate) fn scale_speed_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, first, Site::ScaleSpeedByVariables1)?
            .to_number(arrays),
    );
    let factor =
        crate::trigger::variables::variable_of(game, second, Site::ScaleSpeedByVariables1)?
            .parse_float(&game.state.level_variables.arrays);
    let at = crate::atom::slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::ScaleSpeedByVariables1))?;
    let target = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::ScaleSpeedByVariables1))?;
    if target.io {
        game.state.mcc = Some(crate::contact::Subject::Character(at));
        target.tox *= factor;
        target.toy *= factor;
        game.state.i4 = 0.0;
        while game.state.i4 < game.state.atotal {
            let owns = crate::atom::element(&game.world.atoms.aof, game.state.i4)
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
                == index;
            if owns {
                scale_atom_speed(
                    game,
                    factor,
                    (Site::ScaleSpeedByVariables2, Site::ScaleSpeedByVariables3),
                )?;
            }
            game.state.i4 += 1.0;
        }
    }
    Ok(())
}

/// Case 526: where `Math.floor` of variable B is a character's slot (0 to
/// `playerstotal`), character `Math.floor` of variable A hunts that
/// character's `idd`. A hunter that does not exist throws.
pub(crate) fn set_hunt_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let seeker = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, first, Site::SetHuntByVariables)?
            .to_number(arrays),
    );
    let quarry = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, second, Site::SetHuntByVariables)?
            .to_number(&game.state.level_variables.arrays),
    );
    if quarry >= 0.0 && quarry < game.state.playerstotal {
        let idd = crate::atom::slot(quarry)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(Site::SetHuntByVariables))?
            .idd;
        crate::atom::slot(seeker)
            .and_then(|at| game.world.mens.get_mut(at))
            .ok_or(Stop::Thrown(Site::SetHuntByVariables))?
            .hunt = idd;
    }
    Ok(())
}

/// Case 534: the global `mcc` becomes character `Math.floor` of variable
/// A, which, in play, alive and below its most health, gains `Number`
/// (the runner's `parseFloat`) of variable B health as case 255 does. A
/// character that does not exist throws where `io` is read.
pub(crate) fn heal_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, first, Site::HealByVariables)?
            .to_number(&game.state.level_variables.arrays),
    );
    let at = crate::atom::slot(index).filter(|at| game.world.mens.get(*at).is_some());
    game.state.mcc = at.map(crate::contact::Subject::Character);
    let at = at.ok_or(Stop::Thrown(Site::HealByVariables))?;
    let target = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::HealByVariables))?;
    if is_healable(target) {
        let amount = crate::trigger::variables::variable_of(game, second, Site::HealByVariables)?
            .parse_float(&game.state.level_variables.arrays);
        let target = game
            .world
            .mens
            .get_mut(at)
            .ok_or(Stop::Thrown(Site::HealByVariables))?;
        heal_living(target, amount);
    }
    Ok(())
}
