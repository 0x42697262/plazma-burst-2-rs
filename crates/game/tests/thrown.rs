//! Hand-built checks of where the cell lookup `get_near_box_bsp_at`
//! meets a NaN coordinate and of the throws a `catch` takes ([`catch`]);
//! the `jump_nan` test map replays both in the game loop
//! (target/frame-whole-jump-nan, `replay_on_enter_frame`).
#![cfg(feature = "physics")]

use pb2_game::contact::State;
use pb2_game::site::Site;
use pb2_game::spatial::{NEAR_BOX_COLUMN_LINE, SpatialIndex};
use pb2_game::thrown::{Exception, catch};

/// A grid of two by two cells of 100 units from the origin; the cell of
/// column 1, row 0 holds box 7.
fn grid() -> SpatialIndex {
    SpatialIndex {
        near_box_bsp_stepsize: 100.0,
        near_box_bsp_width: 2.0,
        near_box_bsp_height: 2.0,
        near_box_bsp: vec![vec![vec![], vec![]], vec![vec![7], vec![]]],
        ..SpatialIndex::default()
    }
}

/// A point in the grid reads its cell; an infinity fails a bound test
/// and reads the empty list.
#[test]
fn a_point_reads_its_cell() {
    let index = grid();
    let (mut column, mut row) = (150.0, 50.0);
    assert_eq!(
        index.get_near_box_bsp_at(&mut column, &mut row),
        Some(Some([7_usize].as_slice()))
    );
    assert_eq!((column, row), (1.0, 0.0));
    let (mut column, mut row) = (f64::INFINITY, 50.0);
    assert_eq!(
        index.get_near_box_bsp_at(&mut column, &mut row),
        Some(Some([].as_slice()))
    );
}

/// A NaN row in a column reads `undefined`, `Some(None)`; a NaN column
/// throws, `None`, where `near_box_bsp[NaN]` is `undefined`. Neither
/// reads cell 0, which `ToInt32(NaN)` would give.
#[test]
fn a_nan_coordinate_reads_no_cell() {
    let index = grid();
    let (mut column, mut row) = (150.0, f64::NAN);
    assert_eq!(index.get_near_box_bsp_at(&mut column, &mut row), Some(None));
    let (mut column, mut row) = (f64::NAN, 50.0);
    assert_eq!(index.get_near_box_bsp_at(&mut column, &mut row), None);
    let (mut column, mut row) = (150.0, f64::NAN);
    assert_eq!(
        index.cell_boxes(&mut column, &mut row, Site::NoRagdollsCell),
        Err(Site::NoRagdollsCell)
    );
    let (mut column, mut row) = (f64::NAN, 50.0);
    assert_eq!(
        index.cell_boxes(&mut column, &mut row, Site::NoRagdollsCell),
        Err(NEAR_BOX_COLUMN_LINE)
    );
}

/// A `catch` takes the exception recorded, once.
#[test]
fn a_catch_takes_the_exception_once() {
    let mut state = State::default();
    assert_eq!(catch(&mut state), None);
    state.exception = Some(Exception {
        site: Site::NearBoxLength,
    });
    assert_eq!(
        catch(&mut state),
        Some(Exception {
            site: Site::NearBoxLength
        })
    );
    assert_eq!(catch(&mut state), None);
}
