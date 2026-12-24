//! Writes to the atom arrays that several blocks of `bullet_logic` share.
use crate::atom::{ElementKey, World, slot};
use crate::script_value::ScriptValue;

/// `atim[atom]=0`: the atom's slow ticks start over. `None` where the
/// atom is missing.
pub(crate) fn reset_sleep_time(world: &mut World, atom: impl ElementKey) -> Option<()> {
    *world.atoms.atim.get_mut(slot(atom)?)? = ScriptValue::Number(0.0);
    Some(())
}

/// `Math.sign(value)`: -1, 0 or 1 with the sign of the value, `-0` for
/// `-0`, NaN for NaN.
pub(crate) fn math_sign(value: f64) -> f64 {
    if value > 0.0 {
        return 1.0;
    }
    if value < 0.0 {
        return -1.0;
    }
    value
}
