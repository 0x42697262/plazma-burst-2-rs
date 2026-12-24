//! `set_player_scale`: a character's size, through the rest lengths of
//! its constraints and the radii of its atoms.
use crate::atom::{ElementKey, World, slot};
use crate::contact::{Events, State};
use crate::map_load::level::Level;

/// The smallest scale a character takes.
///
/// Original: literal in `$ТTTTH`, game/scripts/frame2.js:7216–7217
pub(crate) const SMALLEST_SCALE: f64 = 0.001;

/// `list[index]*=ratio`; `None` where `index` names no element, which
/// would set a property of the array.
fn scale_element(list: &mut [f64], index: impl ElementKey, ratio: f64) -> Option<()> {
    *list.get_mut(slot(index)?)? *= ratio;
    Some(())
}

/// Scale character `index` to `scale` (at least 0.001): its 20 constraint
/// rest lengths `chdef` and 8 atom radii `arad` by the ratio of the new
/// scale to the old, then its psi blades. A multiplayer app leaves it.
/// `None` where the character, a constraint or an atom it names is
/// missing, or `redraw_psi` returns `None`.
///
/// Original: `$ТTTTH`, game/scripts/frame2.js:7210–7257
/// Flash: `SetPlayerScale`, `flash/pb2_re34_fla/MainTimeline.as:9716`
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn set_player_scale(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    index: usize,
    scale: f64,
) -> Option<()> {
    if state.mp_mode {
        if state.mp_app {
            return Some(());
        }
    }
    let mut scale = scale;
    if scale < SMALLEST_SCALE {
        scale = SMALLEST_SCALE;
    }
    let character = world.mens.get_mut(index)?;
    let ratio = scale / character.scale;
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
