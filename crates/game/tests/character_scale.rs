//! A character's scale holding any value a level variable can hold (case
//! 221), on hand-built worlds: an array's number follows its text, so a
//! later `push` changes the scale every reader takes; a value whose number
//! is below 0.001 becomes 0.001; any other is kept as it is, and the rest
//! lengths and radii take the ratio of the numbers. The captured values
//! (texts, `undefined`, the clamp, a copy) are replayed from the
//! `variable_scales` map (maps/test/README.md).
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, World};
use pb2_game::constraint::Chains;
use pb2_game::contact::{Events, Player, State};
use pb2_game::level_variables::{ScriptArray, VariableValue};
use pb2_game::map_load::character::CharacterRecord;
use pb2_game::map_load::level::Level;

/// A character whose constraints are all constraint 0 (rest length 10)
/// and whose atoms are all atom 0 (radius 4), at scale 1.
fn world() -> World {
    World {
        mens: vec![Player {
            scale: VariableValue::Number(1.0),
            b_toe: Some(0.0),
            b_leg1: Some(0.0),
            b_leg2: Some(0.0),
            b_arm1: Some(0.0),
            b_arm2: Some(0.0),
            b_body: Some(0.0),
            b_head_start: Some(0.0),
            b_head_end: Some(0.0),
            ..Player::default()
        }],
        chains: Chains {
            chdef: vec![10.0],
            ..Chains::default()
        },
        atoms: Atoms {
            arad: vec![4.0],
            ..Atoms::default()
        },
        ..World::default()
    }
}

/// The level of [`world`]: one character record.
fn level() -> Level {
    Level {
        characters: vec![CharacterRecord::default()],
        ..Level::default()
    }
}

/// The state with the arrays `arrays` among the level variables.
fn state(arrays: Vec<ScriptArray>) -> State {
    let mut state = State::default();
    state.level_variables.arrays = arrays;
    state
}

/// An array of `elements`.
fn array(elements: &[&str]) -> ScriptArray {
    ScriptArray {
        elements: elements
            .iter()
            .map(|element| (*element).to_owned())
            .collect(),
        named: Vec::new(),
    }
}

/// The 20 constraints and 8 atoms of the character are all the same one,
/// so the scale multiplies its rest length 20 times and its radius 8
/// times.
const CONSTRAINTS: i32 = 20;
/// See [`CONSTRAINTS`].
const ATOMS: i32 = 8;

/// An array holding `"2"` scales by 2 and stays the scale; once a `push`
/// makes its text `"2,x"`, every reader takes NaN.
#[test]
fn an_array_scale_follows_its_text() {
    let mut state = state(vec![array(&["2"])]);
    let mut world = world();
    let level = level();
    let mut events = Events::default();
    let scale = VariableValue::Array(pb2_game::level_variables::ArrayId(0));
    let done = pb2_game::character_scale::set_player_scale(
        &mut state,
        &mut world,
        &level,
        &mut events,
        0,
        scale.clone(),
    );
    assert_eq!(done, Some(()));
    assert_eq!(world.mens[0].scale, scale);
    assert_eq!(
        world.mens[0].scale_number(&state.level_variables.arrays),
        2.0
    );
    assert_eq!(world.chains.chdef[0], 10.0 * 2.0_f64.powi(CONSTRAINTS));
    assert_eq!(world.atoms.arad[0], 4.0 * 2.0_f64.powi(ATOMS));
    state.level_variables.arrays[0]
        .elements
        .push("x".to_owned());
    assert!(
        world.mens[0]
            .scale_number(&state.level_variables.arrays)
            .is_nan()
    );
}

/// An empty array reads 0, below 0.001: the scale becomes the number
/// 0.001, not the array.
#[test]
fn an_empty_array_is_the_smallest_scale() {
    let mut state = state(vec![array(&[])]);
    let mut world = world();
    let level = level();
    let mut events = Events::default();
    pb2_game::character_scale::set_player_scale(
        &mut state,
        &mut world,
        &level,
        &mut events,
        0,
        VariableValue::Array(pb2_game::level_variables::ArrayId(0)),
    );
    assert_eq!(world.mens[0].scale, VariableValue::Number(0.001));
}

/// A text that is no number is kept as the scale: the ratio is NaN, and so
/// are the rest lengths and radii; a later number scale then divides by
/// NaN too.
#[test]
fn a_text_scale_is_kept() {
    let mut state = state(Vec::new());
    let mut world = world();
    let level = level();
    let mut events = Events::default();
    let text = VariableValue::Text("abc".to_owned());
    pb2_game::character_scale::set_player_scale(
        &mut state,
        &mut world,
        &level,
        &mut events,
        0,
        text.clone(),
    );
    assert_eq!(world.mens[0].scale, text);
    assert!(world.chains.chdef[0].is_nan());
    assert!(world.atoms.arad[0].is_nan());
    pb2_game::character_scale::set_player_scale(
        &mut state,
        &mut world,
        &level,
        &mut events,
        0,
        VariableValue::Number(1.0),
    );
    assert_eq!(world.mens[0].scale, VariableValue::Number(1.0));
}
