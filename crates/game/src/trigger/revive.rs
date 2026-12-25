//! The action that sets a character's health and its maximum together,
//! and brings it back to life where the health is above zero.
use crate::atom::slot;
use crate::contact::{Event, js_max};
use crate::limb_break::hurt_nopain;
use crate::spawn::spawn_player_immediately;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, parse_number};
use crate::trigger::variables::variable_of;
use crate::trigger::{Action, Game, Stop, may_set_health};
use crate::weapon::changed_gun;
use pb2_js_number::js_floor;

/// `hunt` of a character that hunts nobody.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1582–1582
const NOBODY: f64 = -1.0;

/// The share of its health a revived character's head, body, legs and
/// arms can take before they break.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:1587–1590
const PART_SHARES: (f64, f64, f64, f64) = (0.4, 0.6, 0.5, 0.4);

/// The least health a revived character's part can take before it
/// breaks.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1587–1590
const PART_FLOOR: f64 = 30.0;

/// Case 59: character A's health and maximum health become B. A
/// character left with health above zero is alive: not dead or dying,
/// its gun redrawn, its gui shown and hunting nobody where it is a
/// player or of the local player's team, its parts' health set anew from
/// its health, its broken limbs counted by `hurt_nopain` and the
/// character spawned at once; the local player who was dead tells the
/// match it came back and counts a respawn. `$0ОoHс` and `$eeТОН` are
/// locals of the case.
///
/// # Quirk
/// For a character below 0 the case reports that it was not found with
/// the global `e` (actions.js:1610), which no script declares: the call
/// throws, and the runner's `catch` logs that instead.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1556–1614
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn set_health_and_maximum(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1558)?;
    let health = parse_number(game.level, action, Side::Second, 1559)?;
    if !may_set_health(game.state, 1561)? {
        return Ok(());
    }
    let index = first.to_number();
    if index >= 0.0 {
        let at = first.slot().ok_or(Stop::Thrown(1568))?;
        let character = game.world.mens.get_mut(at).ok_or(Stop::Thrown(1568))?;
        let was_dead = character.dead;
        character.hmax = health;
        character.hea = health;
        if character.hea > 0.0 {
            character.dead = false;
            character.dying = false;
            changed_gun(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(1576))?;
            let character = game.world.mens.get(at).ok_or(Stop::Thrown(1578))?;
            let is_shown = character.isplayer || {
                let team = character.team;
                let local = slot(game.state.mp_myid)
                    .and_then(|me| game.world.mens.get(me))
                    .ok_or(Stop::Thrown(1578))?;
                team == local.team
            };
            if is_shown {
                game.events.push(Event::ShowGui(index));
                game.world.mens.get_mut(at).ok_or(Stop::Thrown(1582))?.hunt = NOBODY;
            }
            let character = game.world.mens.get_mut(at).ok_or(Stop::Thrown(1585))?;
            character.deadtim = 0.0;
            let (head, body, legs, arms) = PART_SHARES;
            character.hp_head = js_max(character.hea * head, PART_FLOOR);
            character.hp_body = js_max(character.hea * body, PART_FLOOR);
            character.hp_legs = js_max(character.hea * legs, PART_FLOOR);
            character.hp_arms = js_max(character.hea * arms, PART_FLOOR);
            hurt_nopain(game.state, game.world, game.events, index, game.clock.0)
                .ok_or(Stop::Untranslated(1593))?;
            spawn_player_immediately(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(1595))?;
            if index == game.state.mp_myid {
                if was_dead {
                    tell_resurrection(game, at)?;
                }
            }
        }
    } else {
        return Err(Stop::Thrown(1610));
    }
    Ok(())
}

/// `$ММ.Event(RELIABLE_RESSURECT, x, y, mens[mp_myid].hea)`, then
/// `mens[mp_myid].respawns++`; the character at `at` is the local player.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1603–1604
fn tell_resurrection(game: &mut Game, at: usize) -> Result<(), Stop> {
    let character = game.world.mens.get_mut(at).ok_or(Stop::Thrown(1603))?;
    game.events.push(Event::Trigger(TriggerEvent::SendResurrect(
        character.position_horizontal,
        character.position_vertical,
        character.hea,
    )));
    character.respawns += 1.0;
    Ok(())
}

/// The lines of one of cases 464, 465 and 498: the health check, the
/// write of the health, the gun change, `hurt_nopain`, the spawn and the
/// report of a character below 0.
#[derive(Debug, Clone, Copy)]
struct ReviveLines {
    check: u32,
    health: u32,
    gun: u32,
    limbs: u32,
    spawn: u32,
    report: u32,
}

/// Which of cases 464, 465 and 498 runs: where the character index and
/// the health come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReviveSource {
    /// Case 464: `Math.floor(A)`, the health `Number` of variable B.
    TargetIndex,
    /// Case 465: `Math.floor` of variable A, the health `Number` of
    /// variable B.
    VariableIndex,
    /// Case 498: `Math.floor` of variable A, the health `Number(B)`.
    VariableIndexTargetHealth,
}

/// The lines of the case of `source`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:5118–5152
/// Original: `$pАTIТ`, game/scripts/actions.js:5153–5187
/// Original: `$pАTIТ`, game/scripts/actions.js:5450–5484
const fn revive_lines(source: ReviveSource) -> ReviveLines {
    match source {
        ReviveSource::TargetIndex => ReviveLines {
            check: 5121,
            health: 5127,
            gun: 5132,
            limbs: 5144,
            spawn: 5145,
            report: 5150,
        },
        ReviveSource::VariableIndex => ReviveLines {
            check: 5156,
            health: 5162,
            gun: 5167,
            limbs: 5179,
            spawn: 5180,
            report: 5185,
        },
        ReviveSource::VariableIndexTargetHealth => ReviveLines {
            check: 5453,
            health: 5459,
            gun: 5464,
            limbs: 5476,
            spawn: 5477,
            report: 5482,
        },
    }
}

/// Cases 464, 465 and 498: the character index ([`ReviveSource`]) goes
/// into the global `i3` (`$0ОoHс`); its health and maximum health become
/// the health, and a character left above zero is brought back as case 59
/// brings one back, without telling the match. An index below 0, or NaN,
/// is reported with `spawn_level_logic_error_if_needed`
/// ([`TriggerEvent::CharacterNotFound`]) and nothing throws; a character
/// past the end throws where its health is written. A and B are the
/// values the runner read before the `switch`; 464 and 465 write A back
/// floored, which the report shows, 498 writes B back converted.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:5118–5152
/// Original: `$pАTIТ`, game/scripts/actions.js:5153–5187
/// Original: `$pАTIТ`, game/scripts/actions.js:5450–5484
#[expect(clippy::float_cmp, reason = "The original compares the teams exactly")]
pub(crate) fn revive_by(
    game: &mut Game,
    action: Action,
    targets: &(TargetValue, TargetValue),
    source: ReviveSource,
) -> Result<(), Stop> {
    let lines = revive_lines(source);
    let (first, second) = targets;
    let index_of = |game: &Game, line: u32| -> Result<f64, Stop> {
        let arrays = &game.state.level_variables.arrays;
        Ok(js_floor(variable_of(game, first, line)?.to_number(arrays)))
    };
    let (index, given_health, shown_index) = match source {
        ReviveSource::TargetIndex => {
            let index = js_floor(first.to_number());
            (index, None, TargetValue::Number(index))
        }
        ReviveSource::VariableIndex => {
            let index = index_of(game, 5154)?;
            (index, None, TargetValue::Number(index))
        }
        ReviveSource::VariableIndexTargetHealth => {
            let health = second.parse_float();
            if !may_set_health(game.state, lines.check)? {
                return Ok(());
            }
            let index = index_of(game, 5456)?;
            (index, Some(health), first.clone())
        }
    };
    if source != ReviveSource::VariableIndexTargetHealth
        && !may_set_health(game.state, lines.check)?
    {
        return Ok(());
    }
    game.state.i3 = index;
    if index >= 0.0 {
        let read_health = |game: &Game| -> Result<f64, Stop> {
            let arrays = &game.state.level_variables.arrays;
            Ok(variable_of(game, second, lines.health)?.parse_float(arrays))
        };
        let health = given_health.map_or_else(|| read_health(game), Ok)?;
        let at = slot(index)
            .filter(|at| game.world.mens.get(*at).is_some())
            .ok_or(Stop::Thrown(lines.health))?;
        let character = game
            .world
            .mens
            .get_mut(at)
            .ok_or(Stop::Thrown(lines.health))?;
        character.hmax = health;
        character.hea = health;
        if character.hea > 0.0 {
            character.dead = false;
            character.dying = false;
            changed_gun(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(lines.gun))?;
            let character = game.world.mens.get(at).ok_or(Stop::Thrown(lines.gun))?;
            let is_shown = character.isplayer || {
                let team = character.team;
                let local = slot(game.state.mp_myid)
                    .and_then(|me| game.world.mens.get(me))
                    .ok_or(Stop::Thrown(lines.gun + 1))?;
                team == local.team
            };
            if is_shown {
                game.events.push(Event::ShowGui(index));
                game.world
                    .mens
                    .get_mut(at)
                    .ok_or(Stop::Thrown(lines.gun + 1))?
                    .hunt = NOBODY;
            }
            let character = game
                .world
                .mens
                .get_mut(at)
                .ok_or(Stop::Thrown(lines.limbs))?;
            character.deadtim = 0.0;
            let (head, body, legs, arms) = PART_SHARES;
            character.hp_head = js_max(character.hea * head, PART_FLOOR);
            character.hp_body = js_max(character.hea * body, PART_FLOOR);
            character.hp_legs = js_max(character.hea * legs, PART_FLOOR);
            character.hp_arms = js_max(character.hea * arms, PART_FLOOR);
            hurt_nopain(game.state, game.world, game.events, index, game.clock.0)
                .ok_or(Stop::Untranslated(lines.limbs))?;
            spawn_player_immediately(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(lines.spawn))?;
        }
    } else {
        let uid = match &game
            .level
            .triggers
            .get(action.trigger)
            .ok_or(Stop::Thrown(lines.report))?
            .uid
        {
            crate::map_load::level::MapText::Text(text) => text.clone(),
            crate::map_load::level::MapText::Undefined => alloc::string::String::from("undefined"),
            crate::map_load::level::MapText::Method => {
                return Err(Stop::Untranslated(lines.report));
            }
        };
        let shown = shown_index
            .to_text()
            .ok_or(Stop::Untranslated(lines.report))?;
        let number = crate::atom::index_value(action.position)
            .ok_or(Stop::Untranslated(lines.report))?
            + 1.0;
        game.events
            .push(Event::Trigger(TriggerEvent::CharacterNotFound(
                uid, number, shown,
            )));
    }
    Ok(())
}
