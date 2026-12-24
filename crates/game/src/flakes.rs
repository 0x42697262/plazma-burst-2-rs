//! `think_of_flakes` (frame2.js:5848–5981): the flakes of snow or rain.
//! Each flake keeps a world position `_x`, `_y` and a depth `_z`; one that
//! leaves the screen by more than `flakes_spreadout` comes back on the
//! other side at a random place, tested with `vertical_trace` for
//! whether it starts under a box, a door or water. It falls, slows, is
//! drawn with parallax by its depth and turns; a shown flake that hits a
//! wall or water fades out. The flakes are the display's, but their
//! numbers are state: the random draws and the traces depend on them.
use crate::atom::slot;
use crate::contact::{State, js_max};
use crate::script_value::read;
use alloc::vec::Vec;
use pb2_js_number::{js_pow, js_sin};

/// `flakes_spreadout` (`$l1AlМ`) where it is declared: how far past the
/// screen a flake may go.
///
/// Original: `$l1AlМ`, game/scripts/frame2.js:5724–5724
const FLAKES_SPREADOUT: f64 = 150.0;

/// A full turn in degrees, for the rotation a flake takes back.
///
/// Original: literal in `$cMcМT`, game/scripts/frame2.js:5892–5892
const FULL_TURN: f64 = 360.0;

/// Share of `gravity` a flake falls with.
///
/// Original: literal in `$cMcМT`, game/scripts/frame2.js:5940–5940
const FALL_SHARE: f64 = 0.5;

/// Share of its speed a flake keeps per tick.
///
/// Original: literal in `$cMcМT`, game/scripts/frame2.js:5944–5945
const DRAG: f64 = 0.8;

/// Factors of the turn: the rotation's share in the phase, the phase's
/// scale, the inner phase's vertical share and scale, and the turn's
/// size in degrees.
///
/// Original: literals in `$cMcМT`, game/scripts/frame2.js:5947–5947
const TURN: (f64, f64, f64, f64, f64) = (0.1, 0.1, 0.1, 0.001, 3.0);

/// Least fade of a flake that hit, and its fade per tick.
///
/// Original: literals in `$cMcМT`, game/scripts/frame2.js:5963–5963
const FADE: (f64, f64) = (0.01, 0.05);

/// One clip `flake` of `flakes`, made by `gen_flakes` (`$сАТ1О`,
/// frame2.js:5764–5846).
#[derive(Debug, Clone, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent properties of the original object"
)]
pub struct Flake {
    /// Added to `graphics_3d_front`, in front of the characters, rather
    /// than behind them in `graphics_3d` (frame2.js:5776–5779).
    pub front: bool,
    /// `origin.x` of its clip (5796).
    pub origin_horizontal: f64,
    /// `origin.y` (5797).
    pub origin_vertical: f64,
    /// `origin.rotation` (5799).
    pub origin_rotation: f64,
    /// World horizontal position, `_x` (`$oIToр`).
    pub flake_horizontal: f64,
    /// World vertical position, `_y` (`$НМIAТ`).
    pub flake_vertical: f64,
    /// Depth, `_z` (`$HoТp0`): the share of the way to the screen's
    /// center a flake is drawn at, and the share of its scale it loses.
    pub depth: f64,
    /// Under a wall or in water, `hit`.
    pub hit: bool,
    /// `alpha`.
    pub alpha: f64,
    /// Opacity of a shown flake, `s_alpha` (`$eMо1p`).
    pub s_alpha: f64,
    /// `visible`.
    pub visible: bool,
    /// `rotation` in degrees.
    pub rotation: f64,
    /// Horizontal speed, `tox`.
    pub tox: f64,
    /// Vertical speed, `toy`.
    pub toy: f64,
    /// Drawn horizontal position, `x`.
    pub position_horizontal: f64,
    /// Drawn vertical position, `y`.
    pub position_vertical: f64,
    /// Scale at no depth, `_scale`.
    pub scale: f64,
    /// `scaleX`.
    pub scale_x: f64,
    /// `scaleY`.
    pub scale_y: f64,
    /// Never hits, `neverhit` (`$АО0оl`).
    pub neverhit: bool,
}

/// The flakes and the globals of their loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Flakes {
    /// `flakes` (`$IAcМp`), as many as `flakes_total`.
    pub flakes: Vec<Flake>,
    /// `flakes_spreadout` (`$l1AlМ`): 150 where it is declared.
    pub flakes_spreadout: f64,
    /// `vtr_i2` (`$pAе0e`), the loop variable of `vertical_trace`.
    pub vtr_i2: f64,
}

impl Default for Flakes {
    fn default() -> Self {
        Self {
            flakes: Vec::new(),
            flakes_spreadout: FLAKES_SPREADOUT,
            vtr_i2: 0.0,
        }
    }
}

/// `list[key]` as a number: NaN where the original reads `undefined`.
fn number_at(list: &[f64], key: f64) -> f64 {
    slot(key)
        .and_then(|index| list.get(index).copied())
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
}

/// `vertical_trace`: no box, door or water with friction lies under the
/// point's column, below it; the loop variable is the global `vtr_i2`.
/// `None` where a door is missing, on which the original throws.
///
/// Original: `$c0е0А`, game/scripts/frame2.js:5728–5750
/// Flash: `VerticalTrace`, `flash/pb2_re34_fla/MainTimeline.as:8690`
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn vertical_trace(
    state: &mut State,
    water: &crate::integration::Water,
    horizontal: f64,
    vertical: f64,
) -> Option<bool> {
    state.flakes.vtr_i2 = 0.0;
    while state.flakes.vtr_i2 < state.boxestotal {
        let index = state.flakes.vtr_i2;
        if horizontal >= number_at(&state.spatial.boxx, index) {
            if horizontal
                <= number_at(&state.spatial.boxx, index) + number_at(&state.spatial.boxw, index)
            {
                if vertical >= number_at(&state.spatial.boxy, index) {
                    return Some(false);
                }
            }
        }
        state.flakes.vtr_i2 += 1.0;
    }
    state.flakes.vtr_i2 = 0.0;
    while state.flakes.vtr_i2 < state.doorstotal {
        let door = state.doors.get(slot(state.flakes.vtr_i2)?)?;
        if horizontal >= door.position_horizontal {
            if horizontal <= door.position_horizontal + door.width {
                if vertical >= door.position_vertical {
                    return Some(false);
                }
            }
        }
        state.flakes.vtr_i2 += 1.0;
    }
    state.flakes.vtr_i2 = 0.0;
    while state.flakes.vtr_i2 < state.watertotal {
        let index = state.flakes.vtr_i2;
        if horizontal >= number_at(&water.wax, index) {
            if horizontal <= number_at(&water.wax, index) + number_at(&water.waw, index) {
                if vertical >= number_at(&water.way, index) {
                    if read(&water.wa_friction, index).is_truthy() {
                        return Some(false);
                    }
                }
            }
        }
        state.flakes.vtr_i2 += 1.0;
    }
    Some(true)
}

/// `water_trace`: the point lies inside a water with friction; the loop
/// variable is the global `i2`.
///
/// Original: `$oМMТр`, game/scripts/frame2.js:5751–5762
/// Flash: `WaterTrace`, `flash/pb2_re34_fla/MainTimeline.as:8743`
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn water_trace(
    state: &mut State,
    water: &crate::integration::Water,
    horizontal: f64,
    vertical: f64,
) -> bool {
    state.i2 = 0.0;
    while state.i2 < state.watertotal {
        let index = state.i2;
        if horizontal >= number_at(&water.wax, index) {
            if horizontal <= number_at(&water.wax, index) + number_at(&water.waw, index) {
                if vertical >= number_at(&water.way, index) {
                    if vertical <= number_at(&water.way, index) + number_at(&water.wah, index) {
                        if read(&water.wa_friction, index).is_truthy() {
                            return true;
                        }
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    false
}

/// The flake at the loop index; `None` where it is missing, on which the
/// original throws.
fn flake(state: &mut State) -> Option<&mut Flake> {
    let index = slot(state.loop_index)?;
    state.flakes.flakes.get_mut(index)
}

/// A flake brought back: `hit` where `vertical_trace` fails, else shown
/// at its own opacity, frame2.js:5857–5867 and its three copies.
#[expect(clippy::if_not_else, reason = "Keep the original branch order")]
fn retest(state: &mut State, water: &crate::integration::Water) -> Option<()> {
    let (horizontal, vertical) = {
        let current = flake(state)?;
        (current.flake_horizontal, current.flake_vertical)
    };
    if !vertical_trace(state, water, horizontal, vertical)? {
        flake(state)?.hit = true;
    } else {
        let current = flake(state)?;
        current.hit = false;
        current.alpha = current.s_alpha;
        current.visible = true;
    }
    Some(())
}

/// Move the flakes of snow or rain; the loop variable is the global `i`.
/// `water` is the water regions `vertical_trace` and `water_trace` read.
/// `None` where the original throws: a flake, a door or a draw is
/// missing.
///
/// Original: `$cMcМT`, game/scripts/frame2.js:5848–5981
/// Flash: `ThinkOfFlakes`, `flash/pb2_re34_fla/MainTimeline.as:8832`
pub fn think_of_flakes(state: &mut State, water: &crate::integration::Water) -> Option<()> {
    state.loop_index = 0.0;
    while state.loop_index < state.flakes_total {
        let spreadout = state.flakes.flakes_spreadout;
        if flake(state)?.flake_horizontal > state.screen_x - state.game_horizontal + spreadout {
            let width = state.screen_x + spreadout * 2.0;
            flake(state)?.flake_horizontal -= width;
            let vertical = state.random()? * (state.screen_y + spreadout * 2.0)
                - state.game_vertical
                - spreadout;
            flake(state)?.flake_vertical = vertical;
            retest(state, water)?;
        }
        if flake(state)?.flake_horizontal < -state.game_horizontal - spreadout {
            let width = state.screen_x + spreadout * 2.0;
            flake(state)?.flake_horizontal += width;
            let vertical = state.random()? * (state.screen_y + spreadout * 2.0)
                - state.game_vertical
                - spreadout;
            flake(state)?.flake_vertical = vertical;
            retest(state, water)?;
        }
        if flake(state)?.flake_vertical > state.screen_y - state.game_vertical + spreadout {
            let height = state.screen_y + spreadout * 2.0;
            flake(state)?.flake_vertical -= height;
            let rotation = state.random()? * FULL_TURN;
            flake(state)?.rotation = rotation;
            let horizontal = state.random()? * (state.screen_x + spreadout * 2.0)
                - state.game_horizontal
                - spreadout;
            flake(state)?.flake_horizontal = horizontal;
            retest(state, water)?;
        }
        if flake(state)?.flake_vertical < -state.game_vertical - spreadout {
            let height = state.screen_y + spreadout * 2.0;
            flake(state)?.flake_vertical += height;
            let horizontal = state.random()? * (state.screen_x + spreadout * 2.0)
                - state.game_horizontal
                - spreadout;
            flake(state)?.flake_horizontal = horizontal;
            retest(state, water)?;
        }
        move_flake(state)?;
        fade_flake(state, water)?;
        state.loop_index += 1.0;
    }
    Some(())
}

/// A flake's step, parallax, scale, fall, drag and turn,
/// frame2.js:5927–5947.
fn move_flake(state: &mut State) -> Option<()> {
    let gspeed = state.gspeed;
    let gravity = state.gravity;
    let (hscreen_x, hscreen_y) = (state.hscreen_x, state.hscreen_y);
    let (game_horizontal, game_vertical) = (state.game_horizontal, state.game_vertical);
    let current = flake(state)?;
    current.flake_horizontal += current.tox * gspeed;
    current.flake_vertical += current.toy * gspeed;
    current.position_horizontal = current.flake_horizontal
        - (current.flake_horizontal - hscreen_x + game_horizontal) * current.depth;
    current.position_vertical = current.flake_vertical
        - (current.flake_vertical - hscreen_y + game_vertical) * current.depth;
    current.scale_y = current.scale * (1.0 - current.depth);
    current.scale_x = current.scale_y;
    current.toy += gravity * FALL_SHARE * gspeed;
    current.tox *= js_pow(DRAG, gspeed);
    current.toy *= js_pow(DRAG, gspeed);
    let (rotation_share, phase_scale, inner_share, inner_scale, size) = TURN;
    current.rotation += js_sin(
        (current.flake_vertical + current.flake_horizontal + current.rotation * rotation_share)
            * phase_scale
            * js_sin(
                (current.flake_vertical * inner_share + current.flake_horizontal) * inner_scale,
            ),
    ) * size
        * gspeed;
    Some(())
}

/// A shown flake that hit fades and hides; one that has not tests
/// whether it hit a wall or water, frame2.js:5955–5979.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn fade_flake(state: &mut State, water: &crate::integration::Water) -> Option<()> {
    if !flake(state)?.neverhit {
        if flake(state)?.visible {
            if flake(state)?.hit {
                fade_hit_flake(state)?;
            } else {
                let (horizontal, vertical) = {
                    let current = flake(state)?;
                    (current.flake_horizontal, current.flake_vertical)
                };
                if !crate::trace::trace_point_no_ragdolls(state, horizontal, vertical)?
                    || water_trace(state, water, horizontal, vertical)
                {
                    flake(state)?.hit = true;
                }
            }
        }
    }
    Some(())
}

/// A flake that hit fades while it shows and hides at no opacity,
/// frame2.js:5962–5965.
fn fade_hit_flake(state: &mut State) -> Option<()> {
    let (least, per_tick) = FADE;
    let gspeed = state.gspeed;
    let current = flake(state)?;
    if current.alpha > 0.0 {
        current.alpha -= js_max(least, per_tick * gspeed);
    } else {
        current.visible = false;
    }
    Some(())
}
