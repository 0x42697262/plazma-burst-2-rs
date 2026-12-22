//! Snow: the drifts `LoadMap` lays on the top edges of the boxes
//! (frame2.js:13776–13803) and `gen_flakes`, which makes the falling
//! flakes into [`crate::flakes::Flakes`]; both find open sky with
//! [`crate::flakes::vertical_trace`]. The drifts and flakes are screen
//! objects; their random draws and the global loop variables `vtr_i2` and
//! `i` are kept.
#![expect(clippy::manual_midpoint, reason = "Keep the original's arithmetic")]
use crate::atom::{World, slot};
use crate::contact::State;
use crate::flakes::{Flake, vertical_trace};
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::lighting::{LightEvent, Lighting};
use crate::projectile::put;
use alloc::vec::Vec;
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_sin};

/// The column width of the top edges, the unit of a drift's position.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13782–13794
const COLUMN: f64 = 10.0;

/// A drift's flakes start and end this many columns from the strip's
/// ends, and are this far apart.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13781–13781
const DRIFT_SPACING: (f64, f64) = (0.25, 0.0625);

/// A flake's test point is this far above the edge, plus a random offset
/// in this range, plus this much more.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13782–13782
const DRIFT_PROBE: (f64, f64, f64) = (10.0, 6.0, 5.0);

/// Half of [`DRIFT_PROBE`]'s random range: the offset is centered.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13782–13795
const JITTER_CENTER: f64 = 3.0;

/// A flake's size: this, plus a random part up to the second value.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13784–13784
const DRIFT_SIZE: (f64, f64) = (9.0, 4.0);

/// Flakes within this many columns of a strip's end shrink.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13787–13791
const DRIFT_TAPER: f64 = 3.0;

/// A flake rises by this share of its size.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13795–13795
const DRIFT_RISE: f64 = 0.8;

/// `flakes_total` when it snows.
///
/// Original: literal in `$сАТ1О`, game/scripts/frame2.js:5768–5768
const FLAKES_TOTAL: f64 = 300.0;

/// A flake's depth: a random part up to the first value, less the second.
///
/// Original: literals in `$сАТ1О`, game/scripts/frame2.js:5773–5773
const FLAKE_DEPTH: (f64, f64) = (200.0, 70.0);

/// A flake's origin offset: a random part up to the first value, less the
/// second.
///
/// Original: literals in `$сАТ1О`, game/scripts/frame2.js:5794–5794
const ORIGIN_RADIUS: (f64, f64) = (30.0, 10.0);

/// A full turn in degrees.
///
/// Original: literals in `$сАТ1О`, game/scripts/frame2.js:5799–5800
const TURN: f64 = 360.0;

/// The alpha `(1-(130-depth)*0.002)*0.6`.
///
/// Original: literals in `$сАТ1О`, game/scripts/frame2.js:5803–5803
const FLAKE_ALPHA: (f64, f64, f64) = (130.0, 0.002, 0.6);

/// Flakes deeper than this never hit anything.
///
/// Original: literal in `$сАТ1О`, game/scripts/frame2.js:5810–5810
const NEVERHIT_DEPTH: f64 = 100.0;

/// A flake's scale: a random part up to the first value, plus the second.
///
/// Original: literals in `$сАТ1О`, game/scripts/frame2.js:5834–5834
const FLAKE_SCALE: (f64, f64) = (0.4, 0.2);

/// The factor the depth is scaled by at the end.
///
/// Original: literal in `$сАТ1О`, game/scripts/frame2.js:5836–5836
const DEPTH_SCALE: f64 = 0.002;

/// A box edge the drift lies on: the box's left edge and top, as
/// `boxx[i]` and `boxy[i]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DriftEdge {
    /// `boxx[i]`.
    pub(crate) left: f64,
    /// `boxy[i]`.
    pub(crate) top: f64,
}

/// The drift on a strip of `length` columns from column `i2`: a flake
/// every sixteenth of a column where the sky above is open, smaller near
/// the strip's ends, in a sprite that is precached and added to the
/// front edge shape. The local `$HОpcl` (`xx`) is the flake's column.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where a random draw is missing;
/// [`LoadError::Thrown`] where [`vertical_trace`] meets a missing door
/// (5737); as [`precache`].
///
/// Original: `$ееААT`, game/scripts/frame2.js:13778–13802
pub(crate) fn draw_drift(
    state: &mut State,
    world: &World,
    (edge, length): (DriftEdge, f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let (margin, spacing) = DRIFT_SPACING;
    let (above, range, beyond) = DRIFT_PROBE;
    let (size, extra) = DRIFT_SIZE;
    let start = edge.left + state.i2 * COLUMN;
    let mut rects = Vec::new();
    let mut along = margin;
    while along <= length - margin {
        let horizontal = start + along * COLUMN;
        let draw = state.random().ok_or(LoadError::Unrepresentable(13782))?;
        let vertical = edge.top - above + (draw * range - JITTER_CENTER) - beyond;
        if trace(state, world, horizontal, vertical)? {
            let draw = state.random().ok_or(LoadError::Unrepresentable(13784))?;
            let mut rad = size + draw * extra;
            if along < DRIFT_TAPER {
                rad = ((rad * along / DRIFT_TAPER) + rad) / 2.0;
            }
            if along > length - DRIFT_TAPER {
                rad = ((rad * (length - along) / DRIFT_TAPER) + rad) / 2.0;
            }
            let left = start + along * COLUMN - rad / 2.0;
            let draw = state.random().ok_or(LoadError::Unrepresentable(13795))?;
            let top = edge.top + (draw * range - JITTER_CENTER) - rad * DRIFT_RISE;
            rects.push((left, top, rad));
        }
        along += spacing;
    }
    precache()?;
    events.push(MapEvent::Light(LightEvent::Snow(rects)));
    Ok(())
}

/// `$oАlМН(clip)`: throw unless the clip's graphics can be precached. A
/// new sprite's `Graphics` always has `attemptPrecaching` (flash.js), so
/// the throw is a dead candidate; the empty branch does nothing.
///
/// # Errors
/// [`LoadError::Thrown`] at 5659 where precaching is missing.
///
/// Original: `$oАlМН`, game/scripts/frame2.js:5651–5678
fn precache() -> Result<(), LoadError> {
    let has_precaching = true;
    if !has_precaching {
        return Err(LoadError::Thrown(5659));
    }
    Ok(())
}

/// With snow, high quality and fast graphics, 300 flakes at random
/// places, depths, turns and sizes, hidden where something is below them
/// unless they are too near to hit anything; otherwise no flakes. The
/// loop variable is the global `i`. The flakes' `no_mouse` is a screen
/// property.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where a random draw is missing;
/// [`LoadError::Thrown`] where [`vertical_trace`] meets a missing door
/// (5737).
///
/// Original: `$сАТ1О`, game/scripts/frame2.js:5764–5847
/// Flash: `GenFlakes`, `flash/pb2_re34_fla/MainTimeline.as:8769`
pub(crate) fn gen_flakes(
    state: &mut State,
    world: &World,
    lighting: &Lighting,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    if !(lighting.flakes_letitsnow && state.hq && state.super_computer) {
        state.flakes_total = 0.0;
        return Ok(());
    }
    state.flakes_total = FLAKES_TOTAL;
    let count = slot(state.flakes_total).ok_or(LoadError::Unrepresentable(5769))?;
    let mut flakes: Vec<Option<Flake>> = Vec::new();
    flakes.resize(count, None);
    state.loop_index = 0.0;
    let result = make_flakes(state, world, &mut flakes, events);
    state.flakes.flakes = flakes.into_iter().flatten().collect();
    result
}

/// The loop of [`gen_flakes`], filling `flakes` at `i`.
///
/// Original: `$сАТ1О`, game/scripts/frame2.js:5770–5841
fn make_flakes(
    state: &mut State,
    world: &World,
    flakes: &mut Vec<Option<Flake>>,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let (depth_range, depth_offset) = FLAKE_DEPTH;
    let (radius_range, radius_offset) = ORIGIN_RADIUS;
    let (alpha_depth, alpha_rate, alpha_scale) = FLAKE_ALPHA;
    let (scale_range, scale_offset) = FLAKE_SCALE;
    while state.loop_index < state.flakes_total {
        let mut draw = |line: u32| state.random().ok_or(LoadError::Unrepresentable(line));
        let depth = draw(5773)? * depth_range - depth_offset;
        let front = depth < 0.0;
        let horizontal_draw = draw(5786)?;
        let vertical_draw = draw(5787)?;
        let angle = draw(5793)? * PI * 2.0;
        let radius = draw(5794)? * radius_range - radius_offset;
        let origin_rotation = draw(5799)? * TURN;
        let rotation = draw(5800)? * TURN;
        events.push(MapEvent::Light(LightEvent::FlakeMade {
            index: state.loop_index,
            front,
        }));
        let spreadout = state.flakes.flakes_spreadout;
        let horizontal = horizontal_draw * (state.screen_x + spreadout * 2.0)
            - state.game_horizontal
            - spreadout;
        let vertical =
            vertical_draw * (state.screen_y + spreadout * 2.0) - state.game_vertical - spreadout;
        let s_alpha = (1.0 - (alpha_depth - depth) * alpha_rate) * alpha_scale;
        let hit = !trace(state, world, horizontal, vertical)?;
        let (new_horizontal, new_vertical, new_scale) = NEW_CLIP;
        let mut flake = Flake {
            front,
            flake_horizontal: horizontal,
            flake_vertical: vertical,
            depth,
            origin_horizontal: js_sin(angle) * radius,
            origin_vertical: js_cos(angle) * radius,
            origin_rotation,
            rotation,
            s_alpha,
            alpha: s_alpha,
            hit,
            neverhit: false,
            visible: true,
            tox: 0.0,
            toy: 0.0,
            scale: 0.0,
            position_horizontal: new_horizontal,
            position_vertical: new_vertical,
            scale_x: new_scale,
            scale_y: new_scale,
        };
        if depth > NEVERHIT_DEPTH {
            flake.neverhit = true;
            flake.hit = false;
            flake.alpha = flake.s_alpha;
            flake.visible = true;
        }
        if flake.hit {
            flake.alpha = 0.0;
            flake.visible = false;
        } else {
            flake.alpha = flake.s_alpha;
            flake.visible = true;
        }
        flake.tox = state.gravity;
        flake.toy = state.gravity;
        flake.scale =
            state.random().ok_or(LoadError::Unrepresentable(5834))? * scale_range + scale_offset;
        flake.depth *= DEPTH_SCALE;
        let at = slot(state.loop_index).ok_or(LoadError::Unrepresentable(5777))?;
        put(flakes, at, None, Some(flake)).ok_or(LoadError::Unrepresentable(5777))?;
        state.loop_index += 1.0;
    }
    Ok(())
}

/// `x`, `y` and `scaleX`, `scaleY` of a new clip, which `gen_flakes`
/// leaves to `think_of_flakes`.
///
/// Original: `MovieClip`, game/scripts/flash.js:687–690
const NEW_CLIP: (f64, f64, f64) = (0.0, 0.0, 1.0);

/// `vertical_trace(x, y)`.
///
/// # Errors
/// [`LoadError::Thrown`] where a door below `doorstotal` does not exist,
/// whose position the original reads on `undefined` (5737).
fn trace(
    state: &mut State,
    world: &World,
    horizontal: f64,
    vertical: f64,
) -> Result<bool, LoadError> {
    vertical_trace(state, &world.water, horizontal, vertical).ok_or(LoadError::Thrown(5737))
}
