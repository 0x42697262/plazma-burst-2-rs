//! Each box enters the grid and gets a hand holder at each top corner a
//! character can hang from; visible doors get one at both top corners;
//! then the door order and the grid's `fixed` flags.
use crate::atom::{World, element, slot};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{ClipRef, Level};
use crate::map_load::stop_address;
use crate::map_load::vehicle::{HAND_HOLDER, create_vehicle};
use crate::trace_no_doors::trace_line_no_doors;
use alloc::vec::Vec;
use pb2_js_number::{js_ceil, js_floor, parse_float_of_number};

/// Margin in world units around a box when it enters the grid.
///
/// Original: literal in `$0cоAHo`, game/scripts/frame2.js:10309–10309
const BOX_MARGIN: f64 = 100.0;

/// How far below a box's top the corner test looks: the loader's own
/// `var $HОpcl` (frame2.js:14089), which shadows the global `xx` of
/// that name.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:11508–11508
const LEDGE_DEPTH: f64 = 75.0;

/// Add box `index` to every grid cell its rectangle, widened by 100
/// units, covers. A reversed range throws unless the box's size is
/// negative, which swaps it.
///
/// # Errors
/// [`LoadError::Thrown`] where the original throws: a reversed range
/// (10326, 10336) or a cell outside the grid (10342).
///
/// Original: `$0cоAHo`, game/scripts/frame2.js:10299–10344
/// Flash: `addNearBoxBSP`, `flash/pb2_re34_fla/MainTimeline.as:12112`
pub(crate) fn add_near_box_bsp(state: &mut State, index: f64) -> Result<(), LoadError> {
    let margin_cells = 0.0;
    let spatial = &mut state.spatial;
    let read = |list: &[f64]| element(list, index).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let left = read(&spatial.boxx);
    let top = read(&spatial.boxy);
    let width = read(&spatial.boxw);
    let height = read(&spatial.boxh);
    let step = spatial.near_box_bsp_stepsize;
    let mut first_column =
        js_floor((left - BOX_MARGIN - spatial.near_box_bsp_left) / step) - margin_cells;
    let mut first_row =
        js_floor((top - BOX_MARGIN - spatial.near_box_bsp_top) / step) - margin_cells;
    let mut last_column =
        js_ceil((left + width + BOX_MARGIN - spatial.near_box_bsp_left) / step) + margin_cells;
    let mut last_row =
        js_ceil((top + height + BOX_MARGIN - spatial.near_box_bsp_top) / step) + margin_cells;
    if first_column > last_column {
        if width < 0.0 {
            core::mem::swap(&mut first_column, &mut last_column);
        } else {
            return Err(LoadError::Thrown(10326));
        }
    }
    if first_row > last_row {
        if height < 0.0 {
            core::mem::swap(&mut first_row, &mut last_row);
        } else {
            return Err(LoadError::Thrown(10336));
        }
    }
    let mut column = first_column;
    while column <= last_column {
        let mut row = first_row;
        while row <= last_row {
            let cell = slot(column)
                .and_then(|at| spatial.near_box_bsp.get_mut(at))
                .and_then(|cells| slot(row).and_then(|at| cells.get_mut(at)))
                .ok_or(LoadError::Thrown(10342))?;
            let pushed = slot(index).ok_or(LoadError::Unrepresentable(10342))?;
            cell.push(pushed);
            row += 1.0;
        }
        column += 1.0;
    }
    Ok(())
}

/// `trace_line_no_doors` with a missing box as an error.
fn clear(state: &mut State, segment: [f64; 4]) -> Result<bool, LoadError> {
    let [from_horizontal, from_vertical, to_horizontal, to_vertical] = segment;
    trace_line_no_doors(
        state,
        from_horizontal,
        from_vertical,
        to_horizontal,
        to_vertical,
    )
    .ok_or(LoadError::Unrepresentable(19158))
}

/// Make a hand holder clip at a position, as `mc`.
fn hand_holder(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    place: (f64, f64),
    side: f64,
    events: &mut Vec<MapEvent>,
) -> Result<usize, LoadError> {
    let at = slot(state.vehiclestotal).ok_or(LoadError::Unrepresentable(15161))?;
    state.mc = ClipRef::Vehicle(at);
    events.push(MapEvent::ClipMade(ClipRef::Vehicle(at)));
    create_vehicle(state, world, level, place, HAND_HOLDER, side, events)?;
    Ok(at)
}

/// Every box enters the grid; a top corner with open space beside it
/// down to 75 below the top, and open space above it, gets a hand holder
/// facing away from the box. The loop variable is the function's `i`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11501–11535
pub(crate) fn place_box_ledges(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    stop_address::set(&mut level.stop_address, 3.0);
    stop_address::note("L-map 3");
    let mut index = 0.0;
    while index < state.boxestotal {
        add_near_box_bsp(state, index)?;
        let depth = LEDGE_DEPTH;
        let spatial = &state.spatial;
        let left = element(&spatial.boxx, index).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let top = element(&spatial.boxy, index).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let width = element(&spatial.boxw, index).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        if clear(state, [left - 15.0, top - 30.0, left - 15.0, top + depth])?
            && clear(state, [left + 5.0, top - 5.0, left + 5.0, top - 50.0])?
        {
            let place = (parse_float_of_number(left), parse_float_of_number(top));
            hand_holder(state, world, level, place, 1.0, events)?;
        }
        let right = left + width;
        if clear(state, [right + 15.0, top - 30.0, right + 15.0, top + depth])?
            && clear(state, [right - 5.0, top - 5.0, right - 5.0, top - 50.0])?
        {
            let place = (
                parse_float_of_number(left + width),
                parse_float_of_number(top),
            );
            hand_holder(
                state,
                world,
                level,
                place,
                parse_float_of_number(-1.0),
                events,
            )?;
        }
        index += 1.0;
    }
    Ok(())
}

/// A visible door gets a hand holder at each top corner, attached to it,
/// with its origin marker hidden.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11551–11583
pub(crate) fn place_door_ledges(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut index = 0.0;
    while index < state.doorstotal {
        let door = slot(index)
            .and_then(|at| level.doors.get(at))
            .cloned()
            .ok_or(LoadError::Thrown(11553))?;
        if door.vis {
            let left = hand_holder(
                state,
                world,
                level,
                (door.position_horizontal, door.position_vertical),
                1.0,
                events,
            )?;
            events.push(MapEvent::VehicleOriginHidden(ClipRef::Vehicle(left)));
            if let Some(vehicle) = world.vehicles.get_mut(left) {
                vehicle.attached = index;
            }
            let right = hand_holder(
                state,
                world,
                level,
                (
                    door.position_horizontal + door.width,
                    door.position_vertical,
                ),
                parse_float_of_number(-1.0),
                events,
            )?;
            events.push(MapEvent::VehicleOriginHidden(ClipRef::Vehicle(right)));
            if let Some(vehicle) = world.vehicles.get_mut(right) {
                vehicle.attached = index;
            }
        }
        index += 1.0;
    }
    Ok(())
}

/// The door order `$MММA0l`, then `fixed=true` on every grid cell, which
/// stores nothing: `Array.prototype.fixed` is an accessor whose setter
/// ignores the value (game/scripts/flash.js:4274). The loop variables are
/// the function's `i` and the global `i2`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11584–11658
pub(crate) fn fix_grid(state: &mut State, level: &mut Level) {
    level.door_order = Vec::new();
    state.i2 = 0.0;
    while state.i2 < state.doorstotal {
        level.door_order.push(state.i2);
        state.i2 += 1.0;
    }
    let mut column = 0.0;
    while column < state.spatial.near_box_bsp_width {
        state.i2 = 0.0;
        while state.i2 < state.spatial.near_box_bsp_height {
            state.i2 += 1.0;
        }
        column += 1.0;
    }
    stop_address::set(&mut level.stop_address, 4.0);
}
