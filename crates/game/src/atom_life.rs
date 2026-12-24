//! Waking, sleeping and disposing atoms, and the first-position
//! corrections recorded for them.
use crate::atom::{ElementKey, World, element, slot};
use crate::atom_hash::{CellRef, NO_ATOM};
use crate::contact::State;
use crate::interpolation::clear_atom_interpolation;
use crate::script_value::{ScriptValue, read, write};

/// Value of `aio` for a disposed atom.
///
/// Original: literal in `$oОI10`, game/scripts/frame2.js:7117–7117
const DISPOSED: f64 = -1.0;

/// Value of a special's `atom` once its atom is disposed.
///
/// Original: literal in `$oОI10`, game/scripts/frame2.js:7101–7101
const NO_SPECIAL_ATOM: f64 = -1.0;

/// Position recorded for an atom at creation.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PositionCorrection {
    /// Atom index, the original `a` property.
    pub atom: f64,
    /// Horizontal position.
    pub position_horizontal: f64,
    /// Vertical position.
    pub position_vertical: f64,
}

/// Multiplayer special effect attached to an atom.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Special {
    /// Atom index, `-1` for none.
    pub atom: f64,
    /// Projectile slot, the property `pul`.
    pub pul: f64,
    /// State of the special, the property `stat`.
    pub stat: f64,
    /// Grenade kind of the special, the property `nadekind`, which the
    /// throw reads below netcode 3 (frame2.js:41374).
    pub nadekind: f64,
}

/// Whether waking an atom also restarts its sleep timer, the original
/// second parameter of `WakeUpAtom`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepTimer {
    /// `true`, the default.
    Reset,
    /// `false`.
    Keep,
}

/// Mark an atom awake.
///
/// Original: `$0Н0Тl`, game/scripts/frame2.js:7065–7080
/// Flash: `WakeUpAtom`, `flash/pb2_re34_fla/MainTimeline.as:9593`
///
/// # Quirk
/// The test of a state other than awake or asleep has an empty body in the
/// HTML5 build.
#[expect(
    clippy::needless_ifs,
    reason = "Keep the original test with its empty body"
)]
pub fn wake_up_atom(world: &mut World, atom: impl ElementKey, timer: SleepTimer) -> Option<()> {
    let state = read(&world.atoms.aio, atom);
    if !state.strictly_equals_boolean(true) && !state.strictly_equals_boolean(false) {}
    write(&mut world.atoms.aio, atom, ScriptValue::Boolean(true))?;
    if timer == SleepTimer::Reset {
        *world.atoms.atim.get_mut(slot(atom)?)? = ScriptValue::Number(0.0);
    }
    Some(())
}

/// Mark an atom asleep.
///
/// Original: `$рНсоО`, game/scripts/frame2.js:7081–7088
/// Flash: `ForceAtomSleep`, `flash/pb2_re34_fla/MainTimeline.as:9605`
///
/// # Quirk
/// As in [`wake_up_atom`], the state test has an empty body.
#[expect(
    clippy::needless_ifs,
    reason = "Keep the original test with its empty body"
)]
pub fn force_atom_sleep(world: &mut World, atom: f64) -> Option<()> {
    let state = read(&world.atoms.aio, atom);
    if !state.strictly_equals_boolean(true) && !state.strictly_equals_boolean(false) {}
    write(&mut world.atoms.aio, atom, ScriptValue::Boolean(false))
}

/// Record the position an atom starts from, for the first physics step
/// that reads it back.
///
/// Original: `$Нер1с`, game/scripts/frame2.js:4641–4648
/// Flash: `SetAtomOriginalPosition`, `flash/pb2_re34_fla/MainTimeline.as:8034`
pub fn set_atom_original_position(world: &mut World, atom: f64, horizontal: f64, vertical: f64) {
    world
        .atom_first_position_corrections
        .push(PositionCorrection {
            atom,
            position_horizontal: horizontal,
            position_vertical: vertical,
        });
}

/// Take the first correction recorded for an atom out of the list.
///
/// Original: `$МlНMo`, game/scripts/frame2.js:4649–4659
/// Flash: `GetAtomOriginalPosition`, `flash/pb2_re34_fla/MainTimeline.as:8043`
pub fn get_atom_original_position(
    world: &mut World,
    atom: impl ElementKey,
) -> Option<PositionCorrection> {
    let mut index = 0;
    while index < world.atom_first_position_corrections.len() {
        let candidate = world.atom_first_position_corrections.get(index)?.atom;
        if atom.equals_number(candidate) {
            let correction = world.atom_first_position_corrections.remove(index);
            return Some(correction);
        }
        index += 1;
    }
    None
}

/// Detach an atom from specials, mark it disposed, drop its interpolation
/// samples and remove it from its hash cell. `None` where the original
/// would read a property of `undefined`.
///
/// Original: `$oОI10`, game/scripts/frame2.js:7089–7126
/// Flash: `DisposeAtom`, `flash/pb2_re34_fla/MainTimeline.as:9613`
///
/// # Quirk
/// The hash cell removal passes the function's loop variable, which holds
/// the length of `mp_specials` by then, instead of the atom.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn dispose_atom(state: &mut State, world: &mut World, atom: impl ElementKey) -> Option<()> {
    let _ = get_atom_original_position(world, atom);
    let mut index = 0.0;
    while index < state.mp_myspecials_total {
        let special = slot(index)
            .and_then(|position| world.mp_myspecials.get_mut(position))
            .and_then(Option::as_mut);
        if let Some(special) = special {
            if atom.equals_number(special.atom) {
                special.atom = NO_SPECIAL_ATOM;
            }
        }
        index += 1.0;
    }
    index = 0.0;
    let mut position = 0;
    while position < world.mp_specials.len() {
        if let Some(special) = world.mp_specials.get_mut(position)?.as_mut() {
            if atom.equals_number(special.atom) {
                special.atom = NO_SPECIAL_ATOM;
            }
        }
        position += 1;
        index += 1.0;
    }
    state.disposing_atom = true;
    {
        write(&mut world.atoms.aio, atom, ScriptValue::Number(DISPOSED))?;
        *world.atoms.aof.get_mut(slot(atom)?)? = f64::INFINITY;
        clear_atom_interpolation(world, atom)?;
    }
    state.disposing_atom = false;
    let key = element(&world.atom_hash.atom_hash_keys, atom);
    let cell = match key {
        Some(hash) => world
            .atom_hash
            .atom_hash_cell(hash, NO_ATOM, state.fps_last)?,
        None => CellRef::SharedEmpty,
    };
    world.atom_hash.delete(cell, index)
}
