//! Actions that switch a lamp on and off, as a projectile breaks one
//! ([`crate::bullet_logic::lamps::light`]).
use crate::site::Site;
use crate::trigger::target::{Side, read};
use crate::trigger::{Action, Game, Stop};

/// The case that switches a lamp on; 55 switches it off.
const LAMP_ON: u32 = 54;

/// Cases 54 and 55: lamp `parse_integer(A)` goes on (54, `turn_on_lamp`)
/// or off (55, `turn_off_lamp`), with its flares and the light map; A is
/// converted and not written back. A lamp past the last adds an element
/// to `lamps_power2`, one further out leaves holes, and one that is no
/// array index names a property ([`crate::number_array::NumberArray`]).
pub(crate) fn switch_lamp(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == LAMP_ON {
        Site::SwitchLamp1
    } else {
        Site::SwitchLamp2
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
