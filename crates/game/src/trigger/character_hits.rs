//! Actions that hit characters: one through its head, or every character
//! in a region through its balance.
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::trigger::characters::{is_inside, looped, region, standing_point};
use crate::trigger::target::{Side, parse_integer, parse_number};
use crate::trigger::{Action, Game, Stop};

/// The share of A each character in the region loses from its balance.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:420–420
const BALANCE_SHARE: f64 = 0.1;

/// Case 10: every character in region B loses `A*0.1` of its balance
/// `stability`: one that stands (`stability>0&&hea>0`) is tested by its
/// position, any other by its toe atom. The loop index is the global
/// `$Осрcр`; region B is read for each character tested, and a region
/// that does not exist throws there.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:406–434
pub(crate) fn shake_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 407)?;
    let second = parse_integer(game.level, action, Side::Second, 408)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, 411)?.clone();
        if current.io {
            let (horizontal, vertical, is_standing) = standing_point(game, &current);
            let line = if is_standing {
                415
            } else {
                425
            };
            let place = region(game, &second, line)?;
            if is_inside(horizontal, vertical, &place) {
                let target = looped(game.state, &mut game.world.mens, 420)?;
                target.stability -= first.to_number() * BALANCE_SHARE;
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// Case 141: character A's head loses B health, `hp_head`, and the
/// character takes the hit (`Hurt`, with its default strength). A
/// character that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2511–2518
pub(crate) fn hurt_head(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2512)?;
    let damage = parse_number(game.level, action, Side::Second, 2513)?;
    let target = first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(2515))?;
    target.hp_head -= damage;
    hurt(
        game.state,
        game.world,
        game.events,
        first.to_number(),
        DEFAULT_HURT_POWER,
        game.clock.0,
    )
    .ok_or(Stop::Untranslated(2517))
}
