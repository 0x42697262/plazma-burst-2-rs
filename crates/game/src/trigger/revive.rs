//! The action that sets a character's health and its maximum together,
//! and brings it back to life where the health is above zero.
use crate::atom::slot;
use crate::contact::{Event, js_max};
use crate::limb_break::hurt_nopain;
use crate::site::Site;
use crate::spawn::spawn_player_immediately;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, parse_number};
use crate::trigger::variables::variable_of;
use crate::trigger::{Action, Game, Stop, may_set_health};
use crate::weapon::changed_gun;
use pb2_js_number::js_floor;

/// `hunt` of a character that hunts nobody.
const NOBODY: f64 = -1.0;

/// The share of its health a revived character's head, body, legs and
/// arms can take before they break.
const PART_SHARES: (f64, f64, f64, f64) = (0.4, 0.6, 0.5, 0.4);

/// The least health a revived character's part can take before it
/// breaks.
const PART_FLOOR: f64 = 30.0;

/// Case 59: character A's health and maximum health become B. A
/// character left with health above zero is alive: not dead or dying,
/// its gun redrawn, its gui shown and hunting nobody where it is a
/// player or of the local player's team, its parts' health set anew from
/// its health, its broken limbs counted by `hurt_nopain` and the
/// character spawned at once; the local player who was dead tells the
/// match it came back and counts a respawn. `i3` and `old_health_shown`
/// are locals of the case.
///
/// # Quirk
/// For a character below 0 the case reports that it was not found with
/// the global `e`, which no script declares: the call throws, and the
/// runner's `catch` logs that instead.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn set_health_and_maximum(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetHealthAndMaximum1)?;
    let health = parse_number(game.level, action, Side::Second, Site::SetHealthAndMaximum2)?;
    if !may_set_health(game.state, Site::SetHealthAndMaximum3)? {
        return Ok(());
    }
    let index = first.to_number();
    if index >= 0.0 {
        let at = first
            .slot()
            .ok_or(Stop::Thrown(Site::SetHealthAndMaximum4))?;
        let character = game
            .world
            .mens
            .get_mut(at)
            .ok_or(Stop::Thrown(Site::SetHealthAndMaximum4))?;
        let was_dead = character.dead;
        character.hmax = health;
        character.hea = health;
        if character.hea > 0.0 {
            character.dead = false;
            character.dying = false;
            changed_gun(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(Site::SetHealthAndMaximum5))?;
            let character = game
                .world
                .mens
                .get(at)
                .ok_or(Stop::Thrown(Site::SetHealthAndMaximum6))?;
            let is_shown = character.isplayer || {
                let team = character.team;
                let local = slot(game.state.mp_myid)
                    .and_then(|me| game.world.mens.get(me))
                    .ok_or(Stop::Thrown(Site::SetHealthAndMaximum6))?;
                team == local.team
            };
            if is_shown {
                game.events.push(Event::ShowGui(index));
                game.world
                    .mens
                    .get_mut(at)
                    .ok_or(Stop::Thrown(Site::SetHealthAndMaximum7))?
                    .hunt = NOBODY;
            }
            let character = game
                .world
                .mens
                .get_mut(at)
                .ok_or(Stop::Thrown(Site::SetHealthAndMaximum8))?;
            character.deadtim = 0.0;
            let (head, body, legs, arms) = PART_SHARES;
            character.hp_head = js_max(character.hea * head, PART_FLOOR);
            character.hp_body = js_max(character.hea * body, PART_FLOOR);
            character.hp_legs = js_max(character.hea * legs, PART_FLOOR);
            character.hp_arms = js_max(character.hea * arms, PART_FLOOR);
            hurt_nopain(game.state, game.world, game.events, index, game.clock.0)
                .ok_or(Stop::Untranslated(Site::SetHealthAndMaximum9))?;
            spawn_player_immediately(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(Site::SetHealthAndMaximum10))?;
            if index == game.state.mp_myid {
                if was_dead {
                    tell_resurrection(game, at)?;
                }
            }
        }
    } else {
        return Err(Stop::Thrown(Site::SetHealthAndMaximum11));
    }
    Ok(())
}

/// `multiplayer.Event(RELIABLE_RESSURECT, x, y, mens[mp_myid].hea)`, then
/// `mens[mp_myid].respawns++`; the character at `at` is the local player.
fn tell_resurrection(game: &mut Game, at: usize) -> Result<(), Stop> {
    let character = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::TellResurrection))?;
    game.events.push(Event::Trigger(TriggerEvent::SendResurrect(
        character.position_horizontal,
        character.position_vertical,
        character.hea,
    )));
    character.respawns += 1.0;
    Ok(())
}

/// The places of one of cases 464, 465 and 498: the health check, the
/// write of the health, the gun change, the shown test, `hurt_nopain`,
/// the spawn and the report of a character below 0.
#[derive(Debug, Clone, Copy)]
struct ReviveLines {
    check: Site,
    health: Site,
    gun: Site,
    shown: Site,
    limbs: Site,
    spawn: Site,
    report: Site,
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
const fn revive_lines(source: ReviveSource) -> ReviveLines {
    match source {
        ReviveSource::TargetIndex => ReviveLines {
            check: Site::ReviveLines1,
            health: Site::ReviveLines2,
            gun: Site::ReviveLines3,
            shown: Site::ReviveLines4,
            limbs: Site::ReviveLines5,
            spawn: Site::ReviveLines6,
            report: Site::ReviveLines7,
        },
        ReviveSource::VariableIndex => ReviveLines {
            check: Site::ReviveLines8,
            health: Site::ReviveLines9,
            gun: Site::ReviveLines10,
            shown: Site::ReviveLines11,
            limbs: Site::ReviveLines12,
            spawn: Site::ReviveLines13,
            report: Site::ReviveLines14,
        },
        ReviveSource::VariableIndexTargetHealth => ReviveLines {
            check: Site::ReviveLines15,
            health: Site::ReviveLines16,
            gun: Site::ReviveLines17,
            shown: Site::ReviveLines18,
            limbs: Site::ReviveLines19,
            spawn: Site::ReviveLines20,
            report: Site::ReviveLines21,
        },
    }
}

/// Cases 464, 465 and 498: the character index ([`ReviveSource`]) goes
/// into the global `i3`; its health and maximum health become the health,
/// and a character left above zero is brought back as case 59 brings one
/// back, without telling the match. An index below 0, or NaN, is reported
/// with `spawn_level_logic_error_if_needed`
/// ([`TriggerEvent::CharacterNotFound`]) and nothing throws; a character
/// past the end throws where its health is written. A and B are the
/// values the runner read before the `switch`; 464 and 465 write A back
/// floored, which the report shows, 498 writes B back converted.
#[expect(clippy::float_cmp, reason = "The original compares the teams exactly")]
pub(crate) fn revive_by(
    game: &mut Game,
    action: Action,
    targets: &(TargetValue, TargetValue),
    source: ReviveSource,
) -> Result<(), Stop> {
    let lines = revive_lines(source);
    let (first, second) = targets;
    let index_of = |game: &Game, line: Site| -> Result<f64, Stop> {
        let arrays = &game.state.level_variables.arrays;
        Ok(js_floor(variable_of(game, first, line)?.to_number(arrays)))
    };
    let (index, given_health, shown_index) = match source {
        ReviveSource::TargetIndex => {
            let index = js_floor(first.to_number());
            (index, None, TargetValue::Number(index))
        }
        ReviveSource::VariableIndex => {
            let index = index_of(game, Site::ReviveBy1)?;
            (index, None, TargetValue::Number(index))
        }
        ReviveSource::VariableIndexTargetHealth => {
            let health = second.parse_float();
            if !may_set_health(game.state, lines.check)? {
                return Ok(());
            }
            let index = index_of(game, Site::ReviveBy2)?;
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
                    .ok_or(Stop::Thrown(lines.shown))?;
                team == local.team
            };
            if is_shown {
                game.events.push(Event::ShowGui(index));
                game.world
                    .mens
                    .get_mut(at)
                    .ok_or(Stop::Thrown(lines.shown))?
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
