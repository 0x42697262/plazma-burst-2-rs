//! The blocks of `LoadMap` after the third pass: the lamps of lit
//! decorations, the lens flares, the light map's step and the map's
//! bounds.
use crate::atom::{World, slot};
use crate::contact::{State, js_max, js_min};
use crate::flare::Flare;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_load::stop_address;
use crate::physics::math_abs;
use crate::projectile::put;
use alloc::vec::Vec;

/// The decorations that light the map: a lamp is added at each, and an
/// earlier lamp within [`LAMP_MERGE_DISTANCE`] is removed.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12813–12831
const LIT_LABELS: [&str; 19] = [
    "antigravity",
    "antigravity_left",
    "antigravity_right",
    "wall_lamp_right_on",
    "wall_lamp_left_on",
    "wall_lamp_up_on",
    "wall_lamp_down_on",
    "back_lamp_vertical_on",
    "back_lamp_horizontal_on",
    "teleport",
    "teleport2",
    "final_place2",
    "ray_left",
    "ray_right",
    "ray_floor",
    "ray_ceil",
    "column_red",
    "column_green",
    "column_blue",
];

/// The labels whose lamp sits above the decoration.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12851–12855
const LAMP_ABOVE: [&str; 4] = ["antigravity", "teleport", "ray_floor", "wall_lamp_up_on"];

/// The labels whose lamp sits below it.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12857–12861
const LAMP_BELOW: [&str; 4] = ["teleport2", "final_place2", "ray_ceil", "wall_lamp_down_on"];

/// The labels whose lamp sits to its right.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12863–12866
const LAMP_RIGHT: [&str; 3] = ["ray_left", "antigravity_right", "wall_lamp_right_on"];

/// The labels whose lamp sits to its left.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12868–12871
const LAMP_LEFT: [&str; 3] = ["ray_right", "antigravity_left", "wall_lamp_left_on"];

/// The distance from a decoration to its lamp.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:12855–12871
const LAMP_OFFSET: f64 = 20.0;

/// A lamp nearer than this, in the sum of both axes, to a lit
/// decoration is removed.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:12835–12835
const LAMP_MERGE_DISTANCE: f64 = 40.0;

/// The power of a decoration's lamp.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:12876–12876
const DECOR_LAMP_POWER: f64 = 0.45;

/// `lamps_power2` of a lamp without a flare, and of one with.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:12877–12889
const LAMP_FLARES: (f64, f64) = (-1.0, 2.0);

/// The divisor of the map's size in the midpoint scratch values.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:12941–12942
const BOUNDS_DIVISOR: f64 = 20.0;

/// Each lit decoration removes the lamps near it and adds its own; the
/// global `i2` is the lamp loop's variable and `i3` the shift's.
///
/// # Errors
/// [`LoadError::Thrown`] where a decoration does not exist;
/// [`LoadError::Unrepresentable`] where a lamp index is not an index.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12808–12882
pub(crate) fn add_decor_lamps(state: &mut State, level: &mut Level) -> Result<(), LoadError> {
    stop_address::note("L-map 6");
    let mut index = 0.0;
    while index < level.decorstotal {
        let decor = slot(index)
            .and_then(|at| level.decors.get(at))
            .ok_or(LoadError::Thrown(12812))?;
        let label = decor.label.clone();
        let (horizontal, vertical) = (decor.position_horizontal, decor.position_vertical);
        if LIT_LABELS.contains(&label.as_str()) {
            remove_near_lamps(state, level, horizontal, vertical)?;
            let mut offset_horizontal = 0.0;
            let mut offset_vertical = 0.0;
            if LAMP_ABOVE.contains(&label.as_str()) {
                offset_vertical = -LAMP_OFFSET;
            }
            if LAMP_BELOW.contains(&label.as_str()) {
                offset_vertical = LAMP_OFFSET;
            }
            if LAMP_RIGHT.contains(&label.as_str()) {
                offset_horizontal = LAMP_OFFSET;
            }
            if LAMP_LEFT.contains(&label.as_str()) {
                offset_horizontal = -LAMP_OFFSET;
            }
            let at = slot(state.lampstotal).ok_or(LoadError::Unrepresentable(12873))?;
            let (no_flare, _) = LAMP_FLARES;
            store(&mut state.lamps_x, at, horizontal + offset_horizontal)?;
            store(&mut state.lamps_y, at, vertical + offset_vertical)?;
            store(&mut level.lamps_power, at, DECOR_LAMP_POWER)?;
            store(&mut state.lamps_power2, at, no_flare)?;
            state.lampstotal += 1.0;
        }
        index += 1.0;
    }
    Ok(())
}

/// The lamps within [`LAMP_MERGE_DISTANCE`] of a lit decoration are
/// removed by shifting the later ones down; the loop goes on at the
/// next index, so the lamp shifted into the removed one's place is not
/// tested.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12833–12846
fn remove_near_lamps(
    state: &mut State,
    level: &mut Level,
    horizontal: f64,
    vertical: f64,
) -> Result<(), LoadError> {
    state.i2 = 0.0;
    while state.i2 < state.lampstotal {
        let at = slot(state.i2).ok_or(LoadError::Unrepresentable(12835))?;
        let lamp_horizontal = state
            .lamps_x
            .get(at)
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let lamp_vertical = state
            .lamps_y
            .get(at)
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let distance = math_abs(horizontal - lamp_horizontal) + math_abs(vertical - lamp_vertical);
        if distance < LAMP_MERGE_DISTANCE {
            state.lampstotal -= 1.0;
            state.i3 = state.i2;
            while state.i3 < state.lampstotal {
                let to = slot(state.i3).ok_or(LoadError::Unrepresentable(12840))?;
                let from = to.saturating_add(1);
                shift(&mut state.lamps_x, to, from)?;
                shift(&mut state.lamps_y, to, from)?;
                shift(&mut level.lamps_power, to, from)?;
                shift(&mut state.lamps_power2, to, from)?;
                state.i3 += 1.0;
            }
        }
        state.i2 += 1.0;
    }
    Ok(())
}

/// `list[to] = list[from]`; an element past the end reads as `undefined`,
/// which only a later sum reads, held as NaN.
fn shift(list: &mut Vec<f64>, to: usize, from: usize) -> Result<(), LoadError> {
    let value = list
        .get(from)
        .copied()
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    store(list, to, value)
}

/// `list[index]=value`, growing the list with holes as an array does.
fn store(list: &mut Vec<f64>, index: usize, value: f64) -> Result<(), LoadError> {
    put(list, index, f64::NAN, value).ok_or(LoadError::Unrepresentable(12873))
}

/// A lens flare for each lamp with a flare, at the lamp, transparent,
/// fading in to power 1. Its `no_mouse` is a screen property.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12884–12902
pub(crate) fn add_flares(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    stop_address::set(&mut level.stop_address, 7.0);
    stop_address::note("L-map 7");
    let (_, with_flare) = LAMP_FLARES;
    state.i2 = 0.0;
    while state.i2 < state.lampstotal {
        let at = slot(state.i2).ok_or(LoadError::Unrepresentable(12889))?;
        let power2 = state.lamps_power2.get(at).copied();
        if power2 == Some(with_flare) {
            let flares = &mut world.flares;
            let flare_at = slot(flares.flarestotal).ok_or(LoadError::Unrepresentable(12891))?;
            let flare = Flare {
                position_horizontal: state
                    .lamps_x
                    .get(at)
                    .copied()
                    .unwrap_or(crate::script_value::UNDEFINED_NUMBER),
                position_vertical: state
                    .lamps_y
                    .get(at)
                    .copied()
                    .unwrap_or(crate::script_value::UNDEFINED_NUMBER),
                alpha: 0.0,
                ..Flare::default()
            };
            put(&mut flares.flare, flare_at, Flare::default(), flare)
                .ok_or(LoadError::Unrepresentable(12891))?;
            put(&mut flares.flare_power, flare_at, f64::NAN, 1.0)
                .ok_or(LoadError::Unrepresentable(12897))?;
            events.push(MapEvent::FlareMade(flares.flarestotal));
            flares.flarestotal += 1.0;
        }
        state.i2 += 1.0;
    }
    Ok(())
}

/// Without a fast computer the light map's step doubles; the map's
/// bounds are those of its boxes (`undefined`, held as NaN, without
/// boxes), and `cx`, `cy` a twentieth of its size. The light map's
/// shape is added to the screen (12947–12949). The locals `$cсс1МO`,
/// `col` and `len` (12916–12925) are not read before 13145.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12906–12949
pub(crate) fn set_bounds(state: &mut State, level: &mut Level, events: &mut Vec<MapEvent>) {
    stop_address::note("L-map 8");
    if !state.super_computer {
        level.step_size *= 2.0;
    }
    let spatial = &state.spatial;
    let first = |list: &Vec<f64>| {
        list.first()
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
    };
    state.g_minx = first(&spatial.boxx);
    state.g_maxx = first(&spatial.boxx) + first(&spatial.boxw);
    state.g_miny = first(&spatial.boxy);
    state.g_maxy = first(&spatial.boxy) + first(&spatial.boxh);
    let mut index = 0.0;
    while index < state.boxestotal {
        let at = slot(index);
        let read = |list: &Vec<f64>| {
            at.and_then(|position| list.get(position))
                .copied()
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
        };
        let spatial = &state.spatial;
        let (left, top) = (read(&spatial.boxx), read(&spatial.boxy));
        let (width, height) = (read(&spatial.boxw), read(&spatial.boxh));
        state.g_minx = js_min(left, state.g_minx);
        state.g_miny = js_min(top, state.g_miny);
        state.g_maxx = js_max(left + width, state.g_maxx);
        state.g_maxy = js_max(top + height, state.g_maxy);
        index += 1.0;
    }
    state.cx = (state.g_maxx - state.g_minx) / BOUNDS_DIVISOR;
    state.cy = (state.g_maxy - state.g_miny) / BOUNDS_DIVISOR;
    events.push(MapEvent::LightShapesAdded);
}
