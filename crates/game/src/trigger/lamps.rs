//! Actions that switch a lamp on and off, as a projectile breaks one
//! ([`crate::bullet_logic::lamps::light`]).
use crate::trigger::target::{Side, read};
use crate::trigger::{Action, Game, Stop};

/// The case that switches a lamp on; 55 switches it off.
///
/// Original: case label of `$pАTIТ`, game/scripts/actions.js:1456–1456
const LAMP_ON: u32 = 54;

/// Cases 54 and 55: lamp `$eАеА0(A)` goes on (54, `$TTОpс`) or off (55,
/// `$О1ОOA`), with its flares and the light map; A is converted and not
/// written back. A lamp past the last adds an element to `lamps_power2`;
/// one that is no array index, or further out, would add a property or
/// holes, which are not kept: it stops.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1456–1461
pub(crate) fn switch_lamp(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == LAMP_ON {
        1457
    } else {
        1460
    };
    let lamp = read(game.level, action, Side::First, line)?
        .parse_integer()
        .to_number();
    let switched = if case == LAMP_ON {
        crate::bullet_logic::lamps::light::turn_on_lamp(
            game.state,
            game.world,
            game.events,
            lamp,
            game.clock.0,
        )
    } else {
        crate::bullet_logic::lamps::light::turn_off_lamp(
            game.state,
            game.world,
            game.events,
            lamp,
            game.clock.0,
        )
    };
    switched.ok_or(Stop::Untranslated(line))
}
