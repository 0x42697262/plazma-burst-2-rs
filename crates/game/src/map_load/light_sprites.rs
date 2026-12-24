//! The lamps' light sprites of `LoadMap`'s light block
//! (frame2.js:13986–14198): for each lamp a radial gradient over the
//! outline its rays trace to the first box edge each one crosses. The
//! sprites are screen objects, kept in
//! [`crate::map_load::lighting::Lighting::lamps_sprites`]; the rays write
//! the globals `i2`, `i4`, `xx2`, `yy2`, `v`, `retux` and `retuy`.
#![expect(
    clippy::if_same_then_else,
    reason = "The original's two branches of the alphas are the same statement"
)]
use crate::atom::slot;
use crate::contact::{State, js_max, js_min};
use crate::map_load::LoadError;
use crate::map_load::level::Level;
use crate::map_load::lighting::LampSprite;
use crate::map_load::stop_address::{self, StopAddress};
use crate::physics::dist2_d;
use crate::projectile::put;
use crate::trace::check_cross_simple_opti;
use alloc::vec::Vec;
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_sin};

/// The gradient's ratios run from 0 to 1 in steps of a tenth, summed as
/// the original sums them.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13988–13992
const RATIO_STEP: f64 = 0.1;

/// The last ratio.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13988–13988
const RATIO_END: f64 = 1.0;

/// An alpha is `1/(ratio*10+0.1)` times the lamp's power.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:14015–14017
const ALPHA_SCALE: (f64, f64) = (10.0, 0.1);

/// The local `$HOoНМ`, the numerator of each alpha.
///
/// Original: `$HOoНМ` in `$ееААT`, game/scripts/frame2.js:14009–14009
const ALPHA_NUMERATOR: f64 = 1.0;

/// A lamp's light diameter is its power times these three factors, in
/// this order.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:14029–14029
const DIAMETER_FACTORS: (f64, f64, f64) = (200.0, 20.0, 1.4);

/// The angle between rays of a lamp without a flare, and of other lamps,
/// in parts of π.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:14079–14079
const RAY_STEPS: (f64, f64) = (0.1, 0.05);

/// `lamps_power2` of a lamp without a flare.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:14079–14079
const NO_FLARE: f64 = -1.0;

/// For each lamp below `i5`, its sprite: the gradient, then each ray from
/// the lamp cut at the nearest box edge it crosses. The ratios and their
/// colors `clrs` (the local `$ММТp1`) and the alphas are the gradient's;
/// the sprite's `Graphics(false)` is made because the local `$1oоТе` is a
/// `let` that is always `false` (10547). The matrix `$IТМlHН` (14025) is
/// never read.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where a lamp index is not one.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13986–14198
pub(crate) fn make_lamp_sprites(state: &mut State, level: &mut Level) -> Result<(), LoadError> {
    let mut ratios = Vec::new();
    let mut colors = Vec::new();
    let mut ratio = 0.0;
    while ratio <= RATIO_END {
        colors.push(0.0);
        ratios.push(ratio);
        ratio += RATIO_STEP;
    }
    stop_address::set(&mut level.stop_address, 1316.0);
    stop_address::note("L-map 1316");
    state.i4 = 0.0;
    while state.i4 < state.i5 {
        let at = slot(state.i4).ok_or(LoadError::Unrepresentable(14014))?;
        let read = |list: &Vec<f64>| {
            list.get(at)
                .copied()
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
        };
        let power = read(&level.lamps_power);
        let power2 = read(&state.lamps_power2);
        let (scale, offset) = ALPHA_SCALE;
        let mut alphas = Vec::new();
        let mut ratio = 0.0;
        while ratio <= RATIO_END {
            if power2 >= 0.0 {
                alphas.push(ALPHA_NUMERATOR / (ratio * scale + offset) * power);
            } else {
                alphas.push(ALPHA_NUMERATOR / (ratio * scale + offset) * power);
            }
            ratio += RATIO_STEP;
        }
        stop_address::set(&mut level.stop_address, 1317.0);
        let (first, second, third) = DIAMETER_FACTORS;
        let diameter = power * first * second * third;
        stop_address::set(&mut level.stop_address, 1318.0);
        let center = (read(&state.lamps_x), read(&state.lamps_y));
        stop_address::set(&mut level.stop_address, 1320.0);
        let (no_flare_step, flare_step) = RAY_STEPS;
        let step = if power2 == NO_FLARE {
            PI * no_flare_step
        } else {
            PI * flare_step
        };
        stop_address::set(&mut level.stop_address, 1321.0);
        let outline = trace_outline(state, &mut level.stop_address, center, (diameter, step));
        stop_address::set(&mut level.stop_address, 1331.0);
        stop_address::set(&mut level.stop_address, 1332.0);
        let sprite = LampSprite {
            center,
            radius: diameter / 2.0,
            ratios: ratios.clone(),
            alphas,
            outline,
        };
        put(&mut level.lighting.lamps_sprites, at, None, Some(sprite))
            .ok_or(LoadError::Unrepresentable(14193))?;
        stop_address::set(&mut level.stop_address, 1333.0);
        state.i4 += 1.0;
    }
    Ok(())
}

/// The outline of a lamp's light: for each angle from 0 below 2π, a ray
/// of half the diameter from the lamp, cut at the nearest crossing with
/// an edge of a box whose bounds overlap it. The locals `$HОpcl`,
/// `$llМTO` (`xx`, `yy`) are the ray's end and `$еTсоTО` its length; the
/// globals `xx2`, `yy2` are the lamp, `v` the distance to a crossing and
/// `i2` the box loop's variable. The statement `v;` (14101) reads the
/// declared global and does nothing.
///
/// Original: `$ееААT`, game/scripts/frame2.js:14085–14179
fn trace_outline(
    state: &mut State,
    address: &mut StopAddress,
    (lamp_horizontal, lamp_vertical): (f64, f64),
    (diameter, step): (f64, f64),
) -> Vec<(f64, f64)> {
    let mut outline = Vec::new();
    let mut angle = 0.0;
    while angle < PI * 2.0 {
        let mut reach = diameter / 2.0;
        stop_address::set(address, 1322.0);
        let mut horizontal = lamp_horizontal + js_sin(angle) * reach;
        let mut vertical = lamp_vertical + js_cos(angle) * reach;
        state.xx2 = lamp_horizontal;
        state.yy2 = lamp_vertical;
        stop_address::set(address, 1323.0);
        state.i2 = 0.0;
        while state.i2 < state.boxestotal {
            let edges = box_edges(state, state.i2);
            let [left, top, right, bottom] = edges;
            let overlaps_horizontally =
                js_max(state.xx2, horizontal) > left && js_min(state.xx2, horizontal) < right;
            if overlaps_horizontally {
                let overlaps_vertically =
                    js_max(state.yy2, vertical) > top && js_min(state.yy2, vertical) < bottom;
                if overlaps_vertically {
                    let sides = [
                        [left, top, right, top],
                        [left, bottom, right, bottom],
                        [left, top, left, bottom],
                        [right, top, right, bottom],
                    ];
                    for (side_address, side) in SIDE_ADDRESSES.into_iter().zip(sides) {
                        stop_address::set(address, side_address);
                        let ray = [horizontal, vertical, state.xx2, state.yy2];
                        if check_cross_simple_opti(state, ray, side) {
                            state.vertical_contact =
                                dist2_d(state.xx2, state.yy2, state.retux, state.retuy);
                            if state.vertical_contact < reach {
                                horizontal = state.retux;
                                vertical = state.retuy;
                                reach = state.vertical_contact;
                            }
                        }
                    }
                    stop_address::set(address, AFTER_SIDES_ADDRESS);
                }
            }
            state.i2 += 1.0;
        }
        horizontal = lamp_horizontal + js_sin(angle) * reach;
        vertical = lamp_vertical + js_cos(angle) * reach;
        stop_address::set(address, 1329.0);
        outline.push((horizontal, vertical));
        stop_address::set(address, 1330.0);
        angle += step;
    }
    outline
}

/// The stop address before the test of each side: top, bottom, left,
/// right.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:14112–14148
const SIDE_ADDRESSES: [f64; 4] = [1324.0, 1325.0, 1326.0, 1327.0];

/// The stop address after the four sides.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:14161–14161
const AFTER_SIDES_ADDRESS: f64 = 1328.0;

/// Box `index`'s left, top, right and bottom edges, as the original sums
/// them: `boxx[i2]+boxw[i2]` and `boxy[i2]+boxh[i2]`; `undefined` reads
/// as NaN.
fn box_edges(state: &State, index: f64) -> [f64; 4] {
    let spatial = &state.spatial;
    let read = |list: &Vec<f64>| {
        slot(index)
            .and_then(|at| list.get(at))
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
    };
    let left = read(&spatial.boxx);
    let top = read(&spatial.boxy);
    [
        left,
        top,
        left + read(&spatial.boxw),
        top + read(&spatial.boxh),
    ]
}
