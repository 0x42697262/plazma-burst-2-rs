//! HTML5-only display interpolation: the last two positions of each atom
//! with their times, and the position drawn between ticks.
use crate::atom::{ElementKey, World, element, slot};
use crate::contact::State;
use crate::physics::get_lite_phys;
use crate::script_value::read;
use alloc::vec::Vec;

/// Samples kept per atom.
///
/// Original: `MAX_INTERPOLATION_SAMPLES`, game/scripts/flash.js:60–60
pub const MAX_INTERPOLATION_SAMPLES: usize = 2;

/// Largest extrapolation factor.
///
/// Original: `MAX_INTERPOLATION_MORPH`, game/scripts/flash.js:61–61
pub const MAX_INTERPOLATION_MORPH: f64 = 2.0;

/// The only sample count the shifting branch supports.
///
/// Original: literal in `$АIcОоТ`, game/scripts/frame2.js:25787–25787
const SUPPORTED_SAMPLES: usize = 2;

/// The NaN V8's runtime writes into a property it adds as a double, the
/// factory's `nan_value`.
///
/// Original: V8 `JSObject::TryFastAddDataProperty`, src/objects/js-objects.cc:3736–3741
const CANONICAL_NAN: u64 = 0x7FF8_0000_0000_0000;

/// A number as the object literal `{x:…,y:…,t:…}` of
/// [`push_atom_interpolation_sample`] holds it: the literal adds each
/// property, and V8 adds a NaN as the canonical one, whatever its bits
/// (tools/oracle/nan-stores.ts: `newProperty` and
/// `newPropertyAtSiteThatRan`); an atom a teleport moved to a NaN place
/// and whose samples it cleared shows it (target/frame-whole-nans).
fn added_property(value: f64) -> f64 {
    if value.is_nan() {
        return f64::from_bits(CANONICAL_NAN);
    }
    value
}

/// One recorded position.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct InterpolationSample {
    /// Horizontal position.
    pub position_horizontal: f64,
    /// Vertical position.
    pub position_vertical: f64,
    /// Time of the tick, the original `t` property.
    pub time: f64,
}

/// Point written by [`interpolated_atom_position`].
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Point {
    /// Horizontal position.
    pub position_horizontal: f64,
    /// Vertical position.
    pub position_vertical: f64,
}

/// Slot of `atom_interpolation_samples` for writing, growing the array
/// with `undefined` as an assignment past its end does.
fn sample_slot(
    samples: &mut Vec<Option<Vec<InterpolationSample>>>,
    key: impl ElementKey,
) -> Option<&mut Option<Vec<InterpolationSample>>> {
    let index = slot(key)?;
    if index >= samples.len() {
        samples.resize(index.checked_add(1)?, None);
    }
    samples.get_mut(index)
}

/// Forget the samples of an atom.
///
/// Original: `$pМ1Аe`, game/scripts/frame2.js:25006–25009
pub fn clear_atom_interpolation(world: &mut World, atom: impl ElementKey) -> Option<()> {
    *sample_slot(&mut world.atom_interpolation_samples, atom)? = None;
    Some(())
}

/// Write the position of an atom to draw at `time` into `target`: blended
/// from its last two samples, or its current position. `None` where a
/// position the original reads is missing.
///
/// Original: `$plA0оo`, game/scripts/frame2.js:25011–25052
pub fn interpolated_atom_position(
    state: &State,
    world: &mut World,
    atom: impl ElementKey,
    time: f64,
    target: &mut Point,
) -> Option<()> {
    let point = target;
    if state.unlimited_screen_refresh_rate {
        let data = slot(atom)
            .and_then(|index| world.atom_interpolation_samples.get_mut(index))
            .and_then(Option::as_mut);
        let usable = data.filter(|samples| samples.len() >= SUPPORTED_SAMPLES);
        match usable {
            None => {
                point.position_horizontal = element(&world.atoms.ax, atom)?;
                point.position_vertical = element(&world.atoms.ay, atom)?;
            }
            Some(samples) => {
                if !state.system_non_stop {
                    samples.first_mut()?.time = time;
                }
                let last_state = samples.first()?;
                let previous_state = samples.get(1)?;
                let mut morph = (time - last_state.time) / (last_state.time - previous_state.time);
                if morph > MAX_INTERPOLATION_MORPH {
                    morph = MAX_INTERPOLATION_MORPH;
                }
                let morph_inv = 1.0 - morph;
                point.position_horizontal = last_state.position_horizontal * morph
                    + previous_state.position_horizontal * morph_inv;
                point.position_vertical = last_state.position_vertical * morph
                    + previous_state.position_vertical * morph_inv;
            }
        }
    } else {
        point.position_horizontal = element(&world.atoms.ax, atom)?;
        point.position_vertical = element(&world.atoms.ay, atom)?;
    }
    Some(())
}

/// Record an atom's current position as its newest sample, shifting the
/// older one out. `None` where the original would throw or read a missing
/// position. A new sample is an object literal, which holds a NaN as the
/// canonical one ([`added_property`]); a store into a sample kept from an
/// earlier tick keeps a NaN's bits.
///
/// Original: `$АIcОоТ`, game/scripts/frame2.js:25779–25809
pub fn push_atom_interpolation_sample(world: &mut World, atom: f64, time: f64) -> Option<()> {
    let horizontal = element(&world.atoms.ax, atom);
    let vertical = element(&world.atoms.ay, atom);
    let data = sample_slot(&mut world.atom_interpolation_samples, atom)?;
    let data = data.get_or_insert_with(Vec::new);
    if data.len() == MAX_INTERPOLATION_SAMPLES {
        if MAX_INTERPOLATION_SAMPLES != SUPPORTED_SAMPLES {
            return None;
        }
        let added = data.first()?.clone();
        let existing = data.get_mut(1)?;
        existing.position_horizontal = added.position_horizontal;
        existing.position_vertical = added.position_vertical;
        existing.time = added.time;
        let added = data.first_mut()?;
        added.position_horizontal = horizontal?;
        added.position_vertical = vertical?;
        added.time = time;
    } else {
        data.insert(
            0,
            InterpolationSample {
                position_horizontal: added_property(horizontal?),
                position_vertical: added_property(vertical?),
                time: added_property(time),
            },
        );
        if data.len() > MAX_INTERPOLATION_SAMPLES {
            data.truncate(MAX_INTERPOLATION_SAMPLES);
        }
    }
    Some(())
}

/// Record a sample for every live atom, except in the reduced physics
/// ticks that integrate nothing.
///
/// Original: `$ТА01р1`, game/scripts/frame2.js:25773–25830
pub fn record_atom_interpolation(state: &State, world: &mut World, time: f64) -> Option<()> {
    let tick_time = time;
    if state.unlimited_screen_refresh_rate {
        let mut index = 0.0;
        while index < state.atotal {
            let is_skipped = get_lite_phys(state.lite_phys) && state.lite_phys_from == 0.0;
            if !read(&world.atoms.aio, index).strictly_equals_number(-1.0) {
                if is_skipped {
                } else {
                    push_atom_interpolation_sample(world, index, tick_time)?;
                }
            }
            index += 1.0;
        }
    }
    Some(())
}
