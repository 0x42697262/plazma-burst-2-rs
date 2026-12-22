//! Hand-built checks of the game loop's callees that no captured scene
//! reaches: `turn_bone3` and `turn_bone4` (vehicles of kinds 0 to 5 and 7)
//! and `check_cross_simple_opti` (a laser sight's ray). Each expected
//! value is the original's arithmetic written out.
#![cfg(feature = "physics")]

use pb2_game::atom::World;
use pb2_game::bone::{turn_bone3, turn_bone4};
use pb2_game::contact::State;
use pb2_game::trace::check_cross_simple_opti;

fn world_with_atom() -> World {
    let mut world = World::default();
    world.atoms.ax = vec![10.0];
    world.atoms.ay = vec![20.0];
    world.atoms.atox = vec![1.0];
    world.atoms.atoy = vec![2.0];
    world.atoms.lax = vec![9.0];
    world.atoms.lay = vec![18.0];
    world
}

/// `turn_bone3` (frame2.js:17918–17931) puts the atom and its speed, and
/// its previous position only with reduced physics.
#[test]
fn turn_bone3_places_the_atom() {
    let mut world = world_with_atom();
    let state = State::default();
    assert!(turn_bone3(&state, &mut world, 0.0, (3.0, 4.0), (5.0, 6.0), 1.0).is_some());
    assert_eq!(world.atoms.ax, [3.0]);
    assert_eq!(world.atoms.ay, [4.0]);
    assert_eq!(world.atoms.atox, [5.0]);
    assert_eq!(world.atoms.atoy, [6.0]);
    assert_eq!(world.atoms.lax, [9.0]);
    assert_eq!(world.atoms.lay, [18.0]);
    let lite = State {
        lite_phys: true,
        ..State::default()
    };
    assert!(turn_bone3(&lite, &mut world, 0.0, (7.0, 8.0), (0.0, 0.0), 1.0).is_some());
    assert_eq!(world.atoms.lax, [7.0]);
    assert_eq!(world.atoms.lay, [8.0]);
    assert!(turn_bone3(&state, &mut world, 1.0, (0.0, 0.0), (0.0, 0.0), 1.0).is_none());
}

/// `turn_bone4` (frame2.js:17850–17867): power 1 at `gspeed` 2 is a share
/// of 0.5; the speed is pulled after the position, by the new gap.
#[test]
fn turn_bone4_pulls_by_a_quarter() {
    let mut world = world_with_atom();
    let state = State {
        gspeed: 2.0,
        lite_phys: true,
        ..State::default()
    };
    assert!(turn_bone4(&state, &mut world, 0.0, (0.0, 0.0), 1.0).is_some());
    assert_eq!(world.atoms.ax, [10.0 - 10.0 * 0.5]);
    assert_eq!(world.atoms.ay, [20.0 - 20.0 * 0.5]);
    assert_eq!(world.atoms.lax, [9.0 - 5.0 * 0.5]);
    assert_eq!(world.atoms.lay, [18.0 - 10.0 * 0.5]);
    assert_eq!(world.atoms.atox, [1.0 - 5.0 * 0.5]);
    assert_eq!(world.atoms.atoy, [2.0 - 10.0 * 0.5]);
    let weak = State {
        gspeed: 0.5,
        lite_phys: true,
        ..State::default()
    };
    let mut world = world_with_atom();
    assert!(turn_bone4(&weak, &mut world, 0.0, (0.0, 0.0), 1.0).is_some());
    assert_eq!(world.atoms.lax, [9.0]);
    assert_eq!(world.atoms.lay, [18.0]);
}

/// `check_cross_simple_opti` (frame2.js:19570–19602): segments whose
/// boxes do not overlap leave `v` and the crossing untouched; crossing
/// segments return their crossing.
#[test]
fn check_cross_simple_opti_tests_the_boxes_first() {
    let mut state = State {
        vertical_contact: 7.0,
        retux: 8.0,
        retuy: 9.0,
        ..State::default()
    };
    assert!(!check_cross_simple_opti(
        &mut state,
        [0.0, 0.0, 1.0, 1.0],
        [5.0, 5.0, 6.0, 6.0]
    ));
    assert_eq!(
        (state.vertical_contact, state.retux, state.retuy),
        (7.0, 8.0, 9.0)
    );
    assert!(check_cross_simple_opti(
        &mut state,
        [0.0, 0.0, 10.0, 10.0],
        [0.0, 10.0, 10.0, 0.0]
    ));
    assert_eq!((state.retux, state.retuy), (5.0, 5.0));
}
