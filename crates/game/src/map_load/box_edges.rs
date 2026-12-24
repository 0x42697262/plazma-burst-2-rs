//! The block of `LoadMap` that draws the panels under the bottom edge of
//! each box where no other box covers it (frame2.js:13147–13371). The
//! drawing is screen work, [`MapEvent::Panel`]s; the loops write the
//! global loop variables `i2` and `i3`, the local `col` keeps its
//! values from one box to the next, and the corner tests write
//! `tracep`.
#![expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original's nested tests and its loose comparisons"
)]
use crate::atom::slot;
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_load::prologue::check_deadline;
use crate::map_load::stop_address;
use alloc::vec::Vec;

/// The width of a column of the panel test.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13162–13186
const COLUMN: f64 = 10.0;

/// The height of a panel strip.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13194–13197
const STRIP: f64 = 16.0;

/// The panel texture of each material, tested in source order; material
/// 0 and 18 share one.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13191–13312
const STRIPS: [(&[f64], &str); 10] = [
    (&[0.0, 18.0], "panel_bottom"),
    (&[3.0], "panel2_bottom"),
    (&[4.0], "panel4_bottom"),
    (&[7.0], "dark_panel_clean_low"),
    (&[8.0], "light_panel_low"),
    (&[9.0], "light_panel_clean_low"),
    (&[10.0], "usurper_bottom"),
    (&[11.0], "industrial"),
    (&[13.0], "white_concrete_underside"),
    (&[17.0], "usurper2_ceiling"),
];

/// The materials whose strips get corner pieces.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13314–13314
const CORNERED: [f64; 6] = [3.0, 0.0, 10.0, 11.0, 13.0, 18.0];

/// The shortest strip that gets corner pieces.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13316–13316
const CORNERED_LENGTH: f64 = 20.0;

/// The corner pieces: the default pair, then the pair of materials 10,
/// 11 and 13.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13318–13335
const CORNERS: [(f64, (&str, &str)); 3] = [
    (10.0, ("usurper_bottom_left", "usurper_bottom_right")),
    (
        11.0,
        ("indrustrial_bottom_left", "indrustrial_bottom_right"),
    ),
    (
        13.0,
        ("white_concrete_bottom_left", "white_concrete_bottom_right"),
    ),
];

/// The default corner pieces.
///
/// Original: literals in `$рIHНp` and `$сТМ0c`, game/scripts/frame2.js:13318–13319
const DEFAULT_CORNERS: (&str, &str) = ("panel_bottom_left", "panel_bottom_right");

/// The width of a corner piece.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13344–13344
const CORNER_WIDTH: f64 = 12.0;

/// How far from a strip's end its corner test looks.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13338–13338
const CORNER_PROBE: f64 = 5.0;

/// The box edges: for each box, the columns of its bottom edge that no
/// other box overlapping its bottom covers are joined into strips, each
/// drawn with its material's texture and, when long enough, corner
/// pieces where the box's corner is free. The shapes `m_shape` and
/// `$oАpеeМ` are made new (13149–13150); the test of the local
/// `$AНIeIT`, a `let` that is always `true` (10545), never makes their
/// graphics (13152–13156): a dead candidate.
///
/// # Errors
/// [`LoadError::Thrown`] where the deadline passed;
/// [`LoadError::Unrepresentable`] where a corner test cannot read the
/// grid.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13145–13371
#[expect(
    unused_assignments,
    reason = "The original sets len to 0 (13180) before the loop that sets it again"
)]
pub(crate) fn draw_box_edges(
    state: &mut State,
    level: &mut Level,
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    stop_address::note("L-map 10");
    events.push(MapEvent::EdgeShapesMade);
    let always_true = true;
    if !always_true {
        events.push(MapEvent::EdgeShapeGraphics);
    }
    let mut col: Vec<Option<bool>> = Vec::new();
    let mut index = 0.0;
    while index < state.boxestotal {
        check_deadline(state, deadline, date_now, events)?;
        let own = box_at(state, level, index);
        state.i2 = 0.0;
        while state.i2 < own.width / COLUMN {
            set_column(&mut col, state.i2, true)?;
            state.i2 += 1.0;
        }
        mark_covered(state, level, &mut col, index, &own)?;
        let mut length = 0.0;
        state.i2 = 0.0;
        while state.i2 < own.width / COLUMN {
            if column(&col, state.i2) {
                length = 0.0;
                while column(&col, state.i2 + length) && state.i2 + length < own.width / COLUMN {
                    length += 1.0;
                }
                draw_strip(state, &own, length, events)?;
                state.i2 += length - 1.0;
            }
            state.i2 += 1.0;
        }
        index += 1.0;
    }
    Ok(())
}

/// A box's edges and material, `undefined` read as NaN.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BoxEdges {
    /// `boxx[i]`.
    left: f64,
    /// `boxy[i]`.
    top: f64,
    /// `boxw[i]`.
    width: f64,
    /// `boxh[i]`.
    height: f64,
    /// `boxmat[i]`.
    material: f64,
}

/// Box `index`.
fn box_at(state: &State, level: &Level, index: f64) -> BoxEdges {
    let spatial = &state.spatial;
    let read = |list: &Vec<f64>| {
        slot(index)
            .and_then(|at| list.get(at))
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
    };
    BoxEdges {
        left: read(&spatial.boxx),
        top: read(&spatial.boxy),
        width: read(&spatial.boxw),
        height: read(&spatial.boxh),
        material: read(&level.boxmat),
    }
}

/// `col[at]`, `undefined` for a hole or past the end, which is falsy.
fn column(col: &[Option<bool>], at: f64) -> bool {
    slot(at)
        .and_then(|position| col.get(position))
        .copied()
        .flatten()
        .unwrap_or(false)
}

/// `col[at] = value`.
fn set_column(col: &mut Vec<Option<bool>>, at: f64, value: bool) -> Result<(), LoadError> {
    let position = slot(at).ok_or(LoadError::Unrepresentable(13163))?;
    crate::projectile::put(col, position, None, Some(value))
        .ok_or(LoadError::Unrepresentable(13163))
}

/// Each other box whose top is above this box's bottom edge and whose
/// bottom is below it, overlapping it horizontally, clears the columns
/// it covers.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13165–13179
fn mark_covered(
    state: &mut State,
    level: &Level,
    col: &mut Vec<Option<bool>>,
    index: f64,
    own: &BoxEdges,
) -> Result<(), LoadError> {
    state.i2 = 0.0;
    while state.i2 < state.boxestotal {
        if index != state.i2 {
            let other = box_at(state, level, state.i2);
            let bottom = own.top + own.height;
            if bottom > other.top {
                if bottom < other.top + other.height {
                    if other.left <= own.left + own.width {
                        if other.left + other.width >= own.left {
                            state.i3 = 0.0;
                            while state.i3 < own.width / COLUMN {
                                let column_left = own.left + state.i3 * COLUMN;
                                if column_left >= other.left {
                                    if column_left < other.left + other.width {
                                        set_column(col, state.i3, false)?;
                                    }
                                }
                                state.i3 += 1.0;
                            }
                        }
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    Ok(())
}

/// One strip of `length` columns from column `i2`: its texture, then
/// its corner pieces.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13191–13361
fn draw_strip(
    state: &mut State,
    own: &BoxEdges,
    length: f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let start = own.left + state.i2 * COLUMN;
    let end = own.left + state.i2 * COLUMN + length * COLUMN;
    let bottom = own.top + own.height;
    for (materials, texture) in STRIPS {
        if materials.contains(&own.material) {
            events.push(MapEvent::Panel {
                texture,
                translate: (0.0, bottom - STRIP),
                corners: [
                    (start, bottom - STRIP),
                    (end, bottom - STRIP),
                    (end, bottom),
                    (start, bottom),
                ],
            });
        }
    }
    if CORNERED.contains(&own.material) {
        if end - start >= CORNERED_LENGTH {
            let mut pieces = DEFAULT_CORNERS;
            for (material, pair) in CORNERS {
                if own.material == material {
                    pieces = pair;
                }
            }
            let (left_piece, right_piece) = pieces;
            if corner_is_free(state, start - CORNER_PROBE, bottom)? {
                events.push(MapEvent::Panel {
                    texture: left_piece,
                    translate: (start, bottom - STRIP),
                    corners: [
                        (start, bottom - STRIP),
                        (start + CORNER_WIDTH, bottom - STRIP),
                        (start + CORNER_WIDTH, bottom),
                        (start, bottom),
                    ],
                });
            }
            if corner_is_free(state, end + CORNER_PROBE, bottom)? {
                events.push(MapEvent::Panel {
                    texture: right_piece,
                    translate: (end - CORNER_WIDTH, bottom - STRIP),
                    corners: [
                        (end - CORNER_WIDTH, bottom - STRIP),
                        (end, bottom - STRIP),
                        (end, bottom),
                        (end - CORNER_WIDTH, bottom),
                    ],
                });
            }
        }
    }
    Ok(())
}

/// `T(x, bottom-5) || (!T(x, bottom+5) && !T(x, bottom-5))` with
/// `trace_point_only_boxes` as `T`, which writes `tracep`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13338–13338
fn corner_is_free(state: &mut State, horizontal: f64, bottom: f64) -> Result<bool, LoadError> {
    let mut tracep = state.tracep;
    let trace = |vertical: f64, tracep: &mut usize| {
        state
            .spatial
            .trace_point_only_boxes(horizontal, vertical, tracep)
            .ok_or(LoadError::Unrepresentable(13338))
    };
    let above = trace(bottom - CORNER_PROBE, &mut tracep)?;
    let result = if above {
        true
    } else {
        let below = trace(bottom + CORNER_PROBE, &mut tracep)?;
        !below && !trace(bottom - CORNER_PROBE, &mut tracep)?
    };
    state.tracep = tracep;
    Ok(result)
}
