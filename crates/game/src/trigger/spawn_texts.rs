//! Actions that show a text over a character, through the pending text
//! `character_text` of the spawn text effect.
use crate::level_variables::{VariableValue, replace_with_variables};
use crate::number_text::number_to_string;
use crate::script_value::string_to_number;
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Stop};

/// The spawn text effect, `effect_kinds` 20.
const SPAWN_TEXT_EFFECT: f64 = 20.0;

/// How far above the head atom the text shows.
const ABOVE_HEAD: f64 = 25.0;

/// Where a text action reads its character.
#[derive(Debug, Clone, Copy)]
pub(crate) enum TextTarget {
    /// `target_b` (case 482).
    Target,
    /// `level_variables[target_b]` (case 550).
    Variable,
}

/// The element `mens[v]` names for a variable's value `v`: a number that
/// is an index, or a value whose text (an array's joined elements) is the
/// canonical text of one; `None` where it reads `undefined`.
fn variable_slot(
    value: &VariableValue,
    arrays: &[crate::level_variables::ScriptArray],
) -> Option<usize> {
    match value {
        VariableValue::Number(number) => crate::atom::slot(*number),
        VariableValue::Undefined
        | VariableValue::Text(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => {
            let text = value.to_text(arrays);
            let number = string_to_number(&text);
            if number_to_string(number) == text {
                return crate::atom::slot(number);
            }
            None
        }
    }
}

/// Cases 482 and 550: `character_text` becomes the text A with the
/// level's variables written in and `to_int` of B (482) or of variable B
/// (550), then the spawn text effect shows at the head atom of character
/// B (550: the variable's value as the key), 25 above, and takes them. A
/// character that does not exist throws where its head atom is read,
/// after `character_text` is set.
pub(crate) fn show_text_over(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    target: TextTarget,
    line: Site,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let text = first.to_text().ok_or(Stop::Untranslated(line))?;
    game.state.spawn_text = Some(replace_with_variables(&game.state.level_variables, &text));
    let (number, at) = match target {
        TextTarget::Target => (second.to_number(), second.slot()),
        TextTarget::Variable => {
            let value = variable_of(game, second, line)?;
            (
                value.to_number(&game.state.level_variables.arrays),
                variable_slot(&value, &game.state.level_variables.arrays),
            )
        }
    };
    game.state.spawn_text_target = pb2_js_number::js_floor(number);
    let head = at
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(line))?
        .b_head_start;
    let horizontal = crate::atom::element(&game.world.atoms.ax, head)
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let vertical = crate::atom::element(&game.world.atoms.ay, head)
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    crate::effect::effect(
        game.state,
        game.world,
        game.events,
        horizontal,
        vertical - ABOVE_HEAD,
        SPAWN_TEXT_EFFECT,
        0.0,
        0.0,
    )
    .ok_or(Stop::Untranslated(line))
}
