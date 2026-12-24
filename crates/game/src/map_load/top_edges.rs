//! The blocks of `LoadMap` after the box edges: whether snow falls
//! (frame2.js:13377–13396), and the panels on the top edge of each box
//! where no box above covers it, with corner pieces and snow drifts
//! (13401–13811). The drawing is screen work, [`MapEvent::Panel`]s and
//! [`LightEvent`]s; the loops write the global loop variables `i2` and
//! `i3`, and the corner tests write `tracep`.
#![expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original's nested tests and its exact comparisons"
)]
use crate::atom::{World, slot};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_load::lighting::LightEvent;
use crate::map_load::prologue::check_deadline;
use crate::map_load::snow::{DriftEdge, draw_drift};
use crate::map_load::stop_address;
use crate::script_value::ScriptValue;
use alloc::vec::Vec;

/// The last month of the new year's snow and the first of the year's
/// end, which `new Date().month` is compared with.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13382–13382
const SNOW_MONTHS: (f64, f64) = (1.0, 11.0);

/// The sky frame under which no snow falls.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13389–13389
const SNOWLESS_SKY: f64 = 5.0;

/// The width of a column of the panel test.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13405–13430
const COLUMN: f64 = 10.0;

/// How a material's top panel is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopPanel {
    /// One texture from the top down by [`FLAT_HEIGHT`].
    Flat(&'static str),
    /// A middle texture and two end pieces, from `OVERHANG.0` above the
    /// top, `OVERHANG.1` high (13449–13474).
    Overhang {
        /// The middle texture.
        middle: &'static str,
        /// The left end piece.
        left: &'static str,
        /// The right end piece.
        right: &'static str,
    },
    /// One texture from `GROUND.0` above the top, one pixel lower, down
    /// to `GROUND.1` (13478–13485).
    Ground(&'static str),
}

/// The top panel of each material, tested in source order.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13436–13721
const TOP_PANELS: [(f64, TopPanel); 21] = [
    (0.0, TopPanel::Flat("panel_top")),
    (
        1.0,
        TopPanel::Overhang {
            middle: "panel_top2",
            left: "panel_top2a",
            right: "panel_top2b",
        },
    ),
    (2.0, TopPanel::Ground("panel_top3")),
    (3.0, TopPanel::Flat("panel2_top")),
    (4.0, TopPanel::Flat("panel4_top")),
    (
        5.0,
        TopPanel::Overhang {
            middle: "grass2",
            left: "grass2b",
            right: "grass2a",
        },
    ),
    (
        6.0,
        TopPanel::Overhang {
            middle: "grass3",
            left: "grass3b",
            right: "grass3a",
        },
    ),
    (7.0, TopPanel::Flat("dark_panel_clean")),
    (8.0, TopPanel::Flat("light_panel")),
    (9.0, TopPanel::Flat("light_panel_clean")),
    (10.0, TopPanel::Flat("usurper_floor")),
    (11.0, TopPanel::Flat("industrial")),
    (12.0, TopPanel::Flat("asphalt")),
    (13.0, TopPanel::Flat("white_concrete")),
    (14.0, TopPanel::Flat("pbfttp_concrete")),
    (15.0, TopPanel::Ground("wet_sand")),
    (16.0, TopPanel::Ground("mud")),
    (17.0, TopPanel::Flat("usurper2_bottom")),
    (18.0, TopPanel::Flat("stone_bricks")),
    (19.0, TopPanel::Flat("wood_tex")),
    (20.0, TopPanel::Ground("rocks")),
];

/// The height of a flat panel and of a corner piece.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13442–13770
const FLAT_HEIGHT: f64 = 16.0;

/// An overhang starts this far above the top and is this high; the
/// middle starts and ends this far inside the strip.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13450–13473
const OVERHANG: (f64, f64, f64) = (23.0, 38.0, 28.0);

/// The left end piece of an overhang starts this far inside the strip;
/// the right one ends [`OVERHANG_RIGHT`] beyond it, less this.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13461–13472
const OVERHANG_INSET: f64 = 1.0;

/// How far the right end piece of an overhang reaches beyond the strip
/// before [`OVERHANG_INSET`] is taken off.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13471–13471
const OVERHANG_RIGHT: f64 = 16.0;

/// A ground panel's fill starts this far above the top, reaches down to
/// the second value less the first, and its outline starts one
/// ([`OVERHANG_INSET`]) lower.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13479–13484
const GROUND: (f64, f64) = (6.0, 26.0);

/// The materials whose strips get corner pieces.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13723–13723
const CORNERED: [f64; 7] = [3.0, 0.0, 10.0, 11.0, 13.0, 14.0, 18.0];

/// The shortest strip that gets corner pieces.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13725–13725
const CORNERED_LENGTH: f64 = 20.0;

/// The default corner pieces.
///
/// Original: `$0AcHAI`, `$MecoHp` in `$ееААT`, game/scripts/frame2.js:13727–13728
const DEFAULT_CORNERS: (&str, &str) = ("panel_top_left", "panel_top_right");

/// The corner pieces of materials 10, 11, 13 and 14; material 13's left
/// piece is the right texture and the reverse, as the original has them.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13730–13749
const CORNERS: [(f64, (&str, &str)); 4] = [
    (10.0, ("usurper_top_left", "usurper_top_right")),
    (11.0, ("indrustrial_left", "indrustrial_right")),
    (
        13.0,
        ("white_concrete_top_right", "white_concrete_top_left"),
    ),
    (14.0, ("pbfttp_corner_left", "pbfttp_corner_right")),
];

/// The width of a corner piece.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13757–13767
const CORNER_WIDTH: f64 = 12.0;

/// How far from a strip's end and from the top its corner test looks.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13751–13762
const CORNER_PROBE: f64 = 5.0;

/// `flakes_letitsnow`: snow falls when forced, or in the months around
/// the new year under any sky but frame 5, and only with high quality
/// graphics.
///
/// # Quirk
/// The month is read as `new Date().month`, a property `Date` objects do
/// not have (the Flash original's `Date.month`): it is `undefined`, both
/// comparisons are false, and only `force_snow` makes snow; the clock
/// the `Date` reads is not used. Pinned by `replay_load_map` at 13818,
/// where every capture has `flakes_letitsnow` false.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13375–13396
pub(crate) fn set_snow_flag(state: &State, level: &mut Level) {
    stop_address::note("L-map 11");
    let month = ScriptValue::Undefined.to_number();
    let (last_new_year_month, first_year_end_month) = SNOW_MONTHS;
    let is_winter = month <= last_new_year_month || month >= first_year_end_month;
    if level.force_snow || is_winter {
        level.lighting.flakes_letitsnow = true;
        if !level.force_snow {
            if level.sky_frame == SNOWLESS_SKY {
                level.lighting.flakes_letitsnow = false;
            }
        }
    } else {
        level.lighting.flakes_letitsnow = false;
    }
    if !state.hq {
        level.lighting.flakes_letitsnow = false;
    }
}

/// The top edges: for each box, the columns of its top edge that no box
/// whose span holds the top covers are joined into strips, each drawn
/// with its material's panel, corner pieces where long enough and the
/// box's corner is free, and a snow drift when snow falls; then the shape
/// is added to the screen. The local `i` is the box index.
///
/// The local `col` keeps the values the box edges left in it
/// (13145–13371); for each box every index this block reads below
/// `boxw[i]/10` is written first, and a read at or past it is joined by
/// `&&` to a test that is false, so those values never decide a result
/// and the list starts empty here. The local `len` is not read after
/// this block.
///
/// # Errors
/// [`LoadError::Thrown`] where the deadline passed or a callee throws;
/// [`LoadError::Unrepresentable`] where a corner test cannot read the
/// grid or a random draw is missing.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13398–13811
#[expect(
    unused_assignments,
    reason = "The original sets len to 0 (13423) before the loop that sets it again"
)]
pub(crate) fn draw_top_edges(
    state: &mut State,
    world: &World,
    level: &mut Level,
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    stop_address::set(&mut level.stop_address, 12.0);
    stop_address::note("L-map 12");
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
                draw_panel(state, &own, length, events);
                draw_corners(state, &own, length, events)?;
                if level.lighting.flakes_letitsnow {
                    let edge = DriftEdge {
                        left: own.left,
                        top: own.top,
                    };
                    draw_drift(state, world, (edge, length), events)?;
                }
                state.i2 += length - 1.0;
            }
            state.i2 += 1.0;
        }
        index += 1.0;
    }
    events.push(MapEvent::Light(LightEvent::EdgeShapeAdded));
    Ok(())
}

/// A box's edges and material, `undefined` read as NaN.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BoxTop {
    /// `boxx[i]`.
    left: f64,
    /// `boxy[i]`.
    top: f64,
    /// `boxw[i]`.
    width: f64,
    /// `boxmat[i]`.
    material: f64,
}

/// Box `index`.
fn box_at(state: &State, level: &Level, index: f64) -> BoxTop {
    let spatial = &state.spatial;
    let read = |list: &Vec<f64>| {
        slot(index)
            .and_then(|at| list.get(at))
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
    };
    BoxTop {
        left: read(&spatial.boxx),
        top: read(&spatial.boxy),
        width: read(&spatial.boxw),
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
    let position = slot(at).ok_or(LoadError::Unrepresentable(13406))?;
    crate::projectile::put(col, position, None, Some(value))
        .ok_or(LoadError::Unrepresentable(13406))
}

/// Each other box whose top is above this box's top and whose bottom is
/// at or below it, overlapping it horizontally, clears the columns it
/// covers; `i2` is the box loop's variable and `i3` the column loop's.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13408–13422
fn mark_covered(
    state: &mut State,
    level: &Level,
    col: &mut Vec<Option<bool>>,
    index: f64,
    own: &BoxTop,
) -> Result<(), LoadError> {
    state.i2 = 0.0;
    while state.i2 < state.boxestotal {
        if index != state.i2 {
            let other = box_at(state, level, state.i2);
            let other_height = slot(state.i2)
                .and_then(|at| state.spatial.boxh.get(at))
                .copied()
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
            if own.top > other.top {
                if own.top <= other.top + other_height {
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

/// One strip of `length` columns from column `i2` gets its material's
/// panel. The ends are summed as the original sums them:
/// `boxx[i]+i2*10` and `boxx[i]+i2*10+len*10`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13436–13721
fn draw_panel(state: &State, own: &BoxTop, length: f64, events: &mut Vec<MapEvent>) {
    let start = own.left + state.i2 * COLUMN;
    let end = own.left + state.i2 * COLUMN + length * COLUMN;
    let top = own.top;
    let (above, high, inside) = OVERHANG;
    let (ground_above, ground_bottom) = GROUND;
    for (material, panel) in TOP_PANELS {
        if own.material != material {
            continue;
        }
        match panel {
            TopPanel::Flat(texture) => events.push(MapEvent::Panel {
                texture,
                translate: (0.0, top),
                corners: [
                    (start, top),
                    (end, top),
                    (end, top + FLAT_HEIGHT),
                    (start, top + FLAT_HEIGHT),
                ],
            }),
            TopPanel::Overhang {
                middle,
                left,
                right,
            } => {
                let upper = top - above;
                let lower = top + high - above;
                events.push(MapEvent::Panel {
                    texture: middle,
                    translate: (0.0, upper),
                    corners: [
                        (start + inside, upper),
                        (end - inside, upper),
                        (end - inside, lower),
                        (start + inside, lower),
                    ],
                });
                events.push(MapEvent::Panel {
                    texture: left,
                    translate: (start, upper),
                    corners: [
                        (start + OVERHANG_INSET, upper),
                        (start + inside, upper),
                        (start + inside, lower),
                        (start + OVERHANG_INSET, lower),
                    ],
                });
                let outer = end + OVERHANG_RIGHT - OVERHANG_INSET;
                events.push(MapEvent::Panel {
                    texture: right,
                    translate: (end - inside, upper),
                    corners: [
                        (end - inside, upper),
                        (outer, upper),
                        (outer, lower),
                        (end - inside, lower),
                    ],
                });
            }
            TopPanel::Ground(texture) => {
                let upper = top - ground_above + OVERHANG_INSET;
                let lower = top + ground_bottom - ground_above;
                events.push(MapEvent::Panel {
                    texture,
                    translate: (0.0, top - ground_above),
                    corners: [(start, upper), (end, upper), (end, lower), (start, lower)],
                });
            }
        }
    }
}

/// The corner pieces of a strip of a cornered material at least
/// [`CORNERED_LENGTH`] long, each where its corner test finds the corner
/// free.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where a corner test cannot read the
/// grid.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13723–13774
fn draw_corners(
    state: &mut State,
    own: &BoxTop,
    length: f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    if !CORNERED.contains(&own.material) {
        return Ok(());
    }
    let start = own.left + state.i2 * COLUMN;
    let end = own.left + state.i2 * COLUMN + length * COLUMN;
    if end - start < CORNERED_LENGTH {
        return Ok(());
    }
    let mut pieces = DEFAULT_CORNERS;
    for (material, pair) in CORNERS {
        if own.material == material {
            pieces = pair;
        }
    }
    let (left_piece, right_piece) = pieces;
    let top = own.top;
    if corner_is_free(state, start - CORNER_PROBE, top)? {
        events.push(MapEvent::Panel {
            texture: left_piece,
            translate: (start, top),
            corners: [
                (start, top),
                (start + CORNER_WIDTH, top),
                (start + CORNER_WIDTH, top + FLAT_HEIGHT),
                (start, top + FLAT_HEIGHT),
            ],
        });
    }
    if corner_is_free(state, end + CORNER_PROBE, top)? {
        events.push(MapEvent::Panel {
            texture: right_piece,
            translate: (end - CORNER_WIDTH, top),
            corners: [
                (end - CORNER_WIDTH, top),
                (end, top),
                (end, top + FLAT_HEIGHT),
                (end - CORNER_WIDTH, top + FLAT_HEIGHT),
            ],
        });
    }
    Ok(())
}

/// `T(x, top+5) || (!T(x, top-5) && !T(x, top+5))` with
/// `trace_point_only_boxes` as `T`, which writes `tracep`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13751–13762
fn corner_is_free(state: &mut State, horizontal: f64, top: f64) -> Result<bool, LoadError> {
    let mut tracep = state.tracep;
    let trace = |vertical: f64, tracep: &mut usize| {
        state
            .spatial
            .trace_point_only_boxes(horizontal, vertical, tracep)
            .ok_or(LoadError::Unrepresentable(13751))
    };
    let below = trace(top + CORNER_PROBE, &mut tracep)?;
    let result = if below {
        true
    } else {
        let above = trace(top - CORNER_PROBE, &mut tracep)?;
        !above && !trace(top + CORNER_PROBE, &mut tracep)?
    };
    state.tracep = tracep;
    Ok(result)
}
