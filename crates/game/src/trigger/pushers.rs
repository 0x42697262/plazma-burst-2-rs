//! Actions that change a pusher: its push, the stability it takes and
//! the damage it deals. A new push wakes the atoms inside.
use crate::atom::{element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::script_value::{ScriptValue, read as read_value};
use crate::site::Site;
use crate::trigger::target::{Side, read};
use crate::trigger::{Action, Game, Stop};
use alloc::vec::Vec;

/// Which property of a pusher an action sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Property {
    /// `pushtox`.
    Horizontal,
    /// `pushtoy`.
    Vertical,
    /// `pushstab`.
    Stability,
    /// `pushdamage`.
    Damage,
}

/// `push<property>[i7]=parseFloat(B)` with `i7=parse_integer(A)`; the
/// pusher index. `None` where `i7` names no element, which sets a
/// property of the array that no `Vec` holds.
fn set(
    game: &mut Game,
    action: Action,
    property: Property,
    (first_line, second_line): (Site, Site),
) -> Result<f64, Stop> {
    let index = read(game.level, action, Side::First, first_line)?.parse_integer();
    let value = read(game.level, action, Side::Second, second_line)?.parse_float();
    let at = index.slot().ok_or(Stop::Untranslated(second_line))?;
    let pushers = &mut game.world.pushers;
    let list: &mut Vec<f64> = match property {
        Property::Horizontal => &mut pushers.pushtox,
        Property::Vertical => &mut pushers.pushtoy,
        Property::Stability => &mut pushers.pushstab,
        Property::Damage => &mut pushers.pushdamage,
    };
    crate::projectile::put(list, at, f64::NAN, value).ok_or(Stop::Untranslated(second_line))?;
    Ok(index.to_number())
}

/// Wake each atom awake or asleep inside pusher `index`; `i6` is a local.
fn wake_inside(game: &mut Game, index: f64, line: Site) -> Result<(), Stop> {
    let mut atom = 0.0;
    while atom < game.state.atotal {
        let state = read_value(&game.world.atoms.aio, atom);
        if state.loosely_equals(ScriptValue::Boolean(false))
            || state.loosely_equals(ScriptValue::Boolean(true))
        {
            let pushers = &game.world.pushers;
            let horizontal = element(&game.world.atoms.ax, atom)
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
            let vertical = element(&game.world.atoms.ay, atom)
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
            let is_inside = horizontal
                > element(&pushers.pushx, index).unwrap_or(crate::script_value::UNDEFINED_NUMBER)
                && horizontal
                    < element(&pushers.pushw, index)
                        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
                && vertical
                    > element(&pushers.pushy, index)
                        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
                && vertical
                    < element(&pushers.pushh, index)
                        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
            if is_inside {
                slot(atom).ok_or(Stop::Untranslated(line))?;
                wake_up_atom(game.world, atom, SleepTimer::Reset)
                    .ok_or(Stop::Untranslated(line))?;
            }
        }
        atom += 1.0;
    }
    Ok(())
}

/// Case 35: pusher A pushes B horizontally, and wakes the atoms inside.
pub(crate) fn set_push_horizontal(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = set(
        game,
        action,
        Property::Horizontal,
        (Site::SetPushHorizontal1, Site::SetPushHorizontal2),
    )?;
    wake_inside(game, index, Site::SetPushHorizontal3)
}

/// Case 36: pusher A pushes B vertically, and wakes the atoms inside.
pub(crate) fn set_push_vertical(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = set(
        game,
        action,
        Property::Vertical,
        (Site::SetPushVertical1, Site::SetPushVertical2),
    )?;
    wake_inside(game, index, Site::SetPushVertical3)
}

/// Case 37: pusher A takes B stability.
pub(crate) fn set_push_stability(game: &mut Game, action: Action) -> Result<(), Stop> {
    set(
        game,
        action,
        Property::Stability,
        (Site::SetPushStability1, Site::SetPushStability2),
    )?;
    Ok(())
}

/// Case 38: pusher A deals B damage.
pub(crate) fn set_push_damage(game: &mut Game, action: Action) -> Result<(), Stop> {
    set(
        game,
        action,
        Property::Damage,
        (Site::SetPushDamage1, Site::SetPushDamage2),
    )?;
    Ok(())
}
