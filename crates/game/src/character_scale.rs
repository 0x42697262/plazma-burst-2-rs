//! `set_player_scale`: a character's size, through the rest lengths of
//! its constraints and the radii of its atoms.
use crate::atom::{ElementKey, World, slot};
use crate::contact::{Events, Player, State};
use crate::level_variables::{ScriptArray, VariableValue};
use crate::map_load::level::Level;

/// The smallest scale a character takes.
pub(crate) const SMALLEST_SCALE: f64 = 0.001;

/// `list[index]*=ratio`; `None` where `index` names no element, which
/// would set a property of the array.
fn scale_element(list: &mut [f64], index: impl ElementKey, ratio: f64) -> Option<()> {
    *list.get_mut(slot(index)?)? *= ratio;
    Some(())
}

impl Player {
    /// `Number(scale)`, which every arithmetic read of the scale takes: a
    /// text by its number, an array by the number of its text (so a later
    /// `push` onto it changes the scale), `undefined`, a plain object or a
    /// method `NaN`. `arrays` are the level variables' arrays.
    #[must_use]
    pub fn scale_number(&self, arrays: &[ScriptArray]) -> f64 {
        self.scale.to_number(arrays)
    }
}

/// Scale character `index` to `scale`, any value a level variable can
/// hold: one whose number is below 0.001 becomes 0.001 (`scale<0.001`
/// compares the number), any other is kept as it is. Its 20 constraint
/// rest lengths `chdef` and 8 atom radii `arad` are multiplied by the
/// ratio of the new scale's number to the old's, then its psi blades are
/// redrawn. A multiplayer app leaves it. `None` where the character, a
/// constraint or an atom it names is missing, or `redraw_psi` returns
/// `None`.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn set_player_scale(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    index: usize,
    scale: VariableValue,
) -> Option<()> {
    if state.mp_mode {
        if state.mp_app {
            return Some(());
        }
    }
    let mut scale = scale;
    let arrays = &state.level_variables.arrays;
    if scale.to_number(arrays) < SMALLEST_SCALE {
        scale = VariableValue::Number(SMALLEST_SCALE);
    }
    let character = world.mens.get_mut(index)?;
    let ratio = scale.to_number(arrays) / character.scale_number(arrays);
    character.scale = scale;
    let character = character.clone();
    let record = level.characters.get(index)?;
    let constraints = [
        character.ch_leg1_max,
        character.ch_leg2_max,
        record.ch_leg1_min,
        record.ch_leg2_min,
        character.ch_leg1_damp,
        character.ch_leg2_damp,
        record.ch_arm1_max,
        record.ch_arm2_max,
        record.ch_arm1_min,
        record.ch_arm2_min,
        character.ch_body,
        character.ch_spine,
        record.ch_shoulder,
        record.ch_head,
        character.ch_body_ang1,
        character.ch_body_ang2,
        record.ch_body_ang3,
        record.ch_body_ang4,
        record.ch_body_ang4b,
        record.ch_body_ang5,
    ];
    for constraint in constraints {
        scale_element(&mut world.chains.chdef, constraint, ratio)?;
    }
    let atoms = [
        character.b_toe,
        character.b_leg1,
        character.b_leg2,
        character.b_arm1,
        character.b_arm2,
        character.b_body,
        character.b_head_start,
        character.b_head_end,
    ];
    for atom in atoms {
        scale_element(&mut world.atoms.arad, atom, ratio)?;
    }
    crate::weapon::redraw_psi(state, world, events, character.idd)
}
