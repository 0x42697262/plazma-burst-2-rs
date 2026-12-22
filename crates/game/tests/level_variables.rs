//! Hand-built checks of `replace_with_variables` and `set_hint`
//! (frame2.js:43641–43687): no captured scene sets a level variable, as
//! the trigger actions that do are not translated. Each expected text is
//! the original's `split(key).join(value)` written out, and agrees with
//! frame2.js:43646–43687 run in Node on the same variables.
#![cfg(feature = "physics")]

use pb2_game::contact::State;
use pb2_game::level_variables::{LevelVariable, VariableValue, replace_with_variables, set_hint};

fn variable(name: &str, value: VariableValue) -> LevelVariable {
    LevelVariable {
        name: name.to_owned(),
        value,
    }
}

/// With no variables the text is kept.
#[test]
fn no_variables_keep_the_text() {
    assert_eq!(
        replace_with_variables(&[], "Try not to kill yourself."),
        "Try not to kill yourself."
    );
}

/// A longer name is replaced before a shorter one it contains, and a
/// number is written as `String(number)` gives it.
#[test]
fn longer_names_go_first() {
    let variables = [
        variable("_a", VariableValue::Text("short".to_owned())),
        variable("_ab", VariableValue::Number(1.5)),
    ];
    assert_eq!(
        replace_with_variables(&variables, "x _ab _a"),
        "x 1.5 short"
    );
}

/// `for in` visits array indices first, ascending: "10" is replaced after
/// "2" though added before it, and "1" (shorter) last of the three.
#[test]
fn array_indices_are_visited_first() {
    let variables = [
        variable("10", VariableValue::Text("ten".to_owned())),
        variable("2", VariableValue::Text("two".to_owned())),
        variable("1", VariableValue::Text("one".to_owned())),
    ];
    assert_eq!(replace_with_variables(&variables, "10 2 1"), "ten two one");
}

/// An empty name splits between every character, twice: a found name is
/// listed twice (frame2.js:43656 and 43671), as the original returns
/// for `$рITАM({"":"-"}, "abc")` run in Node.
#[test]
fn an_empty_name_joins_between_characters_twice() {
    let variables = [variable("", VariableValue::Text("-".to_owned()))];
    assert_eq!(replace_with_variables(&variables, "abc"), "a---b---c");
}

/// `set_hint` writes the replaced text into `current_hint`.
#[test]
fn set_hint_writes_current_hint() {
    let mut state = State {
        level_variables: vec![variable("_n", VariableValue::Number(3.0))],
        ..State::default()
    };
    set_hint(&mut state, "Wave _n");
    assert_eq!(state.hint.current_hint, "Wave 3");
}
