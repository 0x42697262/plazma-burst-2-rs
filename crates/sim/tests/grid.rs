//! Grid validation and single-wall queries.
#![no_std]
#![forbid(unsafe_code)]

use pb2_sim::{Rectangle, WallGrid};

const MINIMUM: f64 = -500.0;
const FLOOR: Rectangle = Rectangle {
    left: 0.0,
    top: 100.0,
    width: 200.0,
    height: 20.0,
};

#[test]
fn empty_or_nonfinite_grid_is_rejected() {
    assert!(WallGrid::new(FLOOR, 0).is_none());
    assert!(
        WallGrid::new(
            Rectangle {
                width: f64::INFINITY,
                ..FLOOR
            },
            1
        )
        .is_none()
    );
}

#[test]
fn coverage_requires_positive_extents_and_finite_edges() -> Result<(), &'static str> {
    let grid = WallGrid::new(FLOOR, 1).ok_or("valid floor")?;
    for wall in [
        Rectangle { width: 0., ..FLOOR },
        Rectangle {
            height: 0.,
            ..FLOOR
        },
        Rectangle {
            left: f64::INFINITY,
            ..FLOOR
        },
        Rectangle {
            top: f64::NAN,
            ..FLOOR
        },
        Rectangle {
            left: f64::MAX,
            width: f64::MAX,
            ..FLOOR
        },
        Rectangle {
            top: f64::MAX,
            height: f64::MAX,
            ..FLOOR
        },
    ] {
        assert!(grid.coverage(wall).is_none());
    }
    for wall in [
        Rectangle {
            left: -f64::MAX,
            width: f64::MAX,
            ..FLOOR
        },
        Rectangle {
            top: -f64::MAX,
            height: f64::MAX,
            ..FLOOR
        },
    ] {
        assert!(grid.coverage(wall).is_some());
    }
    Ok(())
}

#[cfg(feature = "floor-fall")]
#[test]
fn approaching_floor_requires_an_interior_horizontal_coordinate() -> Result<(), &'static str> {
    let grid = WallGrid::new(FLOOR, 1).ok_or("floor")?;
    for edge in [FLOOR.left, FLOOR.left + FLOOR.width] {
        assert!(pb2_sim::FloorFall::in_grid(edge, MINIMUM, grid, FLOOR).is_none());
    }
    Ok(())
}
