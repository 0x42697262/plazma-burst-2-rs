//! The second pass's `lamp` element, which calls
//! [`crate::gravitator_sound::trace_bg`].
use crate::atom::slot;
use crate::contact::{State, js_min};
use crate::gravitator_sound::trace_bg;
use crate::map_load::LoadError;
use crate::map_load::attributes::Attributes;
use crate::map_load::first_pass::push_synonym;
use crate::map_load::level::Level;
use crate::map_load::stop_address;
use crate::projectile::put;
use alloc::vec::Vec;

/// The largest power of a lamp.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:12208–12208
const MAX_POWER: f64 = 100.0;

/// `lamps_power2` of a lamp with a flare.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:12209–12209
const FLARE: f64 = 2.0;

/// `lamps_power2` of a lamp without a flare.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:12231–12231
const NO_FLARE: f64 = -1.0;

/// The line of the lamp's first write.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12206–12206
const LAMP_LINE: u32 = 12206;

/// A `lamp` element: written at `lampstotal`, and counted when it has a
/// flare or stands on a background, after the stop address 4004 (12203). The read
/// `lamps_sprites[lampstotal]` (12210) has no effect: the array exists.
/// The branch for a lamp with a flare (12213–12229) is empty.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where `lampstotal` is not an index;
/// as `push_synonym`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12201–12240
pub(crate) fn add_lamp(
    state: &mut State,
    level: &mut Level,
    attributes: &Attributes,
) -> Result<(), LoadError> {
    stop_address::set(&mut level.stop_address, 4004.0);
    let index = slot(state.lampstotal).ok_or(LoadError::Unrepresentable(LAMP_LINE))?;
    store(&mut state.lamps_x, index, attributes.float("x"))?;
    store(&mut state.lamps_y, index, attributes.float("y"))?;
    store(
        &mut level.lamps_power,
        index,
        js_min(attributes.float("power"), MAX_POWER),
    )?;
    store(&mut state.lamps_power2, index, FLARE)?;
    let has_flare = attributes.is("flare", "true") || attributes.float("flare") > 0.0;
    if !has_flare {
        store(&mut state.lamps_power2, index, NO_FLARE)?;
    }
    let power2 = state
        .lamps_power2
        .get(index)
        .copied()
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let horizontal = state
        .lamps_x
        .get(index)
        .copied()
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let vertical = state
        .lamps_y
        .get(index)
        .copied()
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let is_kept = if power2 == FLARE {
        true
    } else {
        trace_bg(state, level, horizontal, vertical).ok_or(LoadError::Unrepresentable(9149))?
    };
    if is_kept {
        push_synonym(level, &attributes.get("uid"), state.lampstotal)?;
        state.lampstotal += 1.0;
    }
    Ok(())
}

/// `list[index]=value`, growing the list with holes as an array does.
fn store(list: &mut Vec<f64>, index: usize, value: f64) -> Result<(), LoadError> {
    put(list, index, f64::NAN, value).ok_or(LoadError::Unrepresentable(LAMP_LINE))
}
