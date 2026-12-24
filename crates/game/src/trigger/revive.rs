//! The action that sets a character's health and its maximum together,
//! and brings it back to life where the health is above zero.
use crate::atom::slot;
use crate::contact::{Event, js_max};
use crate::limb_break::hurt_nopain;
use crate::spawn::spawn_player_immediately;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, parse_integer, parse_number};
use crate::trigger::{Action, Game, Stop, may_set_health};
use crate::weapon::changed_gun;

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
