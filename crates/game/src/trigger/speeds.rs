//! Actions that read a character's speed into a variable or set it, with
//! the speeds of the atoms it owns, from a variable (cases 425 to 432,
//! 434 and 435). A and B are the values the runner read before the `switch`
//! (`$ОIo1o`, `$сp0pН`); `$НpНoс` is `Math.floor` and `Number` is
//! `parseFloat` (actions.js:12–23).
use crate::contact::Player;
use crate::level_variables::{VariableValue, write_variable};
use crate::script_value::ScriptValue;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::{name_of, variable_of};
use crate::trigger::{Game, Stop};
use pb2_js_number::{js_floor, js_pow, js_sqrt};

/// Which speed of a character a case reads or sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    /// `tox`, with the atoms' `atox`.
    Horizontal,
    /// `toy`, with the atoms' `atoy`.
    Vertical,
}

/// The exponent of `Math.pow(v,2)`.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:4928–4928
const SQUARE: f64 = 2.0;

/// `mens[index]`; `undefined` there throws at `line`.
fn character_at<'game>(game: &'game Game, index: f64, line: u32) -> Result<&'game Player, Stop> {
    crate::atom::slot(index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(line))
}

/// `mens[index]` to write; `undefined` there throws at `line`.
fn character_at_mut<'world>(
    game: &'world mut Game,
    index: f64,
    line: u32,
) -> Result<&'world mut Player, Stop> {
    crate::atom::slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// A character's `tox` or `toy`.
fn speed_of(character: &Player, axis: Axis) -> f64 {
    match axis {
        Axis::Horizontal => character.tox,
        Axis::Vertical => character.toy,
    }
}

/// `$НpНoс(level_variables[v])`: the variable a target names, floored.
fn floored_variable(game: &Game, target: &TargetValue, line: u32) -> Result<f64, Stop> {
    let arrays = &game.state.level_variables.arrays;
    let value = variable_of(game, target, line)?;
    Ok(js_floor(value.to_number(arrays)))
}

/// `Number(level_variables[v])`: the variable a target names through
/// `parseFloat`.
fn parsed_variable(game: &Game, target: &TargetValue, line: u32) -> Result<f64, Stop> {
    let value = variable_of(game, target, line)?;
    Ok(value.parse_float(&game.state.level_variables.arrays))
}

/// Cases 425 and 426: variable A takes `tox` (425) or `toy` (426) of
/// character `$НpНoс(B)`; a character that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4882–4887
pub(crate) fn read_speed(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    axis: Axis,
) -> Result<(), Stop> {
    let line = match axis {
        Axis::Horizontal => 4883,
        Axis::Vertical => 4886,
    };
    let (first, second) = targets;
    let index = js_floor(second.to_number());
    let speed = speed_of(character_at(game, index, line)?, axis);
    let name = name_of(first, line)?;
    write_variable(game.state, line, name, VariableValue::Number(speed));
    Ok(())
}

/// Cases 427 and 428: variable A takes `tox` (427) or `toy` (428) of
/// the character variable B names, floored; a character that does not
/// exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4888–4893
pub(crate) fn read_speed_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    axis: Axis,
) -> Result<(), Stop> {
    let line = match axis {
        Axis::Horizontal => 4889,
        Axis::Vertical => 4892,
    };
    let (first, second) = targets;
    let index = floored_variable(game, second, line)?;
    let speed = speed_of(character_at(game, index, line)?, axis);
    let name = name_of(first, line)?;
    write_variable(game.state, line, name, VariableValue::Number(speed));
    Ok(())
}

/// The lines of one of cases 429 to 432: the loop test, the store into
/// the atoms' speeds, and the character's.
#[derive(Debug, Clone, Copy)]
struct SetLines {
    /// `if(aof[i]!=owner)continue;`.
    test: u32,
    /// `atox[i]=…` or `atoy[i]=…`, a keyed store site.
    atom: u32,
    /// `mens[owner][tox]=…` or `[toy]`.
    character: u32,
}

/// The lines of cases 429, 430, 431 and 432.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4894–4923
const SET_LINES: [SetLines; 4] = [
    SetLines {
        test: 4897,
        atom: 4898,
        character: 4900,
    },
    SetLines {
        test: 4905,
        atom: 4906,
        character: 4908,
    },
    SetLines {
        test: 4912,
        atom: 4913,
        character: 4915,
    },
    SetLines {
        test: 4919,
        atom: 4920,
        character: 4922,
    },
];

/// Where a set case finds its character: A itself (429, 430) or the
/// variable A names (431, 432).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner {
    /// `$НpНoс(A)`.
    Target,
    /// `$НpНoс(level_variables[A])`.
    Variable,
}

/// Cases 429 to 432: every atom of character A (429, 430), or of the
/// character variable A names (431, 432), and then the character itself
/// take `Number(level_variables[B])` as horizontal (429, 431) or vertical
/// (430, 432) speed. Owners compare loosely (`!=`); the loop index is the
/// global `action_atom_index`, and the atom stores are keyed stores of
/// their own ([`crate::double_elements::ElementStoreSites`]). The owner is
/// read anew at each test and the value at each store; a character that
/// does not exist throws after the loop.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4894–4923
#[expect(
    clippy::float_cmp,
    reason = "The original compares loosely, both numbers"
)]
pub(crate) fn set_speed(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    axis: Axis,
    owner: Owner,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let lines = match (owner, axis) {
        (Owner::Target, Axis::Horizontal) => SET_LINES[0],
        (Owner::Target, Axis::Vertical) => SET_LINES[1],
        (Owner::Variable, Axis::Horizontal) => SET_LINES[2],
        (Owner::Variable, Axis::Vertical) => SET_LINES[3],
    };
    let floored_first = js_floor(first.to_number());
    let owner_of = |game: &Game| -> Result<f64, Stop> {
        match owner {
            Owner::Target => Ok(floored_first),
            Owner::Variable => floored_variable(game, first, lines.test),
        }
    };
    game.state.action_atom_index = ScriptValue::Number(0.0);
    while game.state.action_atom_index.to_number() < game.state.atotal {
        let index = game.state.action_atom_index.to_number();
        let atom_owner = crate::atom::element(&game.world.atoms.aof, index)
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let skips = atom_owner != owner_of(game)?;
        if !skips {
            let value = parsed_variable(game, second, lines.atom)?;
            let at = crate::atom::slot(index).ok_or(Stop::Untranslated(lines.atom))?;
            let stores = &mut game.state.element_store_sites;
            let list = match axis {
                Axis::Horizontal => &mut game.world.atoms.atox,
                Axis::Vertical => &mut game.world.atoms.atoy,
            };
            let element = list.get_mut(at).ok_or(Stop::Untranslated(lines.atom))?;
            stores.store(lines.atom, element, value);
        }
        game.state.action_atom_index = ScriptValue::Number(index + 1.0);
    }
    let index = js_floor(owner_of(game)?);
    let value = parsed_variable(game, second, lines.character)?;
    let character = character_at_mut(game, index, lines.character)?;
    match axis {
        Axis::Horizontal => character.tox = value,
        Axis::Vertical => character.toy = value,
    }
    Ok(())
}

/// Cases 434 and 435: variable A takes the speed of character
/// `$НpНoс(B)` (434) or of the character variable B names (435),
/// `Math.sqrt(Math.pow(tox,2)+Math.pow(toy,2))`; a character that does
/// not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4927–4932
pub(crate) fn read_speed_length(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    owner: Owner,
) -> Result<(), Stop> {
    let line = match owner {
        Owner::Target => 4928,
        Owner::Variable => 4931,
    };
    let (first, second) = targets;
    let index_of = |game: &Game| -> Result<f64, Stop> {
        match owner {
            Owner::Target => Ok(js_floor(second.to_number())),
            Owner::Variable => floored_variable(game, second, line),
        }
    };
    let horizontal = character_at(game, index_of(game)?, line)?.tox;
    let vertical = character_at(game, index_of(game)?, line)?.toy;
    let length = js_sqrt(js_pow(horizontal, SQUARE) + js_pow(vertical, SQUARE));
    let name = name_of(first, line)?;
    write_variable(game.state, line, name, VariableValue::Number(length));
    Ok(())
}
