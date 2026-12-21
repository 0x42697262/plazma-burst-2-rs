//! Validate inputs to the floor simulation.
#![forbid(unsafe_code)]
#![no_std]

use pb2_sim::FloorFall;

const CENTER: f64 = 100.;
const START: f64 = 90.;
const FLOOR: f64 = 100.;

#[test]
fn invalid_initial_coordinates_cannot_start_a_fall() {
    assert!(FloorFall::new(f64::NAN, START, FLOOR).is_none());
    assert!(FloorFall::new(CENTER, f64::NEG_INFINITY, FLOOR).is_none());
    assert!(FloorFall::new(CENTER, START, f64::INFINITY).is_none());
    assert!(FloorFall::new(CENTER, FLOOR, FLOOR).is_none());
}
