//! The red screen edges, the stage clips `stage["pb"+n]` for `n` 0 to 4:
//! `hurt_my_player` fades them in and the game loop fades them out
//! (frame2.js:41527–41591). Their `visible` and `alpha` are plain clip
//! state (game/scripts/flash.js:622–630), but the game loop reads the local
//! player only for an edge that is shown with an opacity above 0, so where
//! that player is missing the original throws only then: the edges are kept
//! here so that the translation stops where the original does.
use crate::atom::{World, slot};
use crate::contact::State;
use crate::physics::math_abs;
use crate::script_value::ScriptValue;

/// Edge clips `pb0` to `pb4`.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41541, 41564
const EDGE_TOTAL: usize = 5;

/// The edge clips the soft modes use, and with the overlay `pb4`.
///
/// Original: literals in `$1ОHоОА` and `$cHIIH`, game/scripts/frame2.js:15603, 15632, 41541, 41564
const EDGE_COUNTS: (f64, f64) = (4.0, 5.0);

/// `psychoblood_mode` values with four edges, and the one with five.
///
/// Original: literals in `$1ОHоОА` and `$cHIIH`, game/scripts/frame2.js:15586, 15613, 41529, 41562
const MODES: (f64, f64, f64) = (1.0, 3.0, 2.0);

/// The edges toward the hit, left, right, below and above, and the
/// overlay `pb4`.
///
/// Original: literals in `$1ОHоОА`, game/scripts/frame2.js:15591–15600, 15631–15643
const EDGE_SIDES: (f64, f64, f64, f64, f64) = (0.0, 1.0, 2.0, 3.0, 4.0);

/// Opacity per damage of the hit edge in the soft modes and in mode 2,
/// and of every edge.
///
/// Original: literals in `$1ОHоОА`, game/scripts/frame2.js:15591, 15618, 15605, 15631
const HURT_FADE_IN: (f64, f64, f64) = (0.1, 0.3, 0.015);

/// Most opacity of an edge after a hit.
///
/// Original: literal in `$1ОHоОА`, game/scripts/frame2.js:15608–15609
const HURT_MOST: f64 = 0.9;

/// Share of the most health above which an edge fades quickly.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41546, 41569
const HEALTHY_SHARE: f64 = 0.5;

/// `global_regen_delay` from which an edge fades quickly.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41548, 41571
const SLOW_REGEN_DELAY: f64 = 10.0;

/// Fade per tick of `gspeed2` in the soft modes.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41549–41549
const SOFT_FADE: f64 = 0.05;

/// Fades per tick of `gspeed2` in mode 2: quick, alive, and below 0
/// health.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41572–41577
const STRONG_FADES: (f64, f64, f64) = (0.02, 0.01, 0.005);

/// Most opacity of an edge while it fades.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41554–41555, 41583–41584
const FADE_MOST: f64 = 0.6;

/// One edge clip's `visible` and `alpha`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScreenEdge {
    /// The clip is shown.
    pub visible: bool,
    /// The clip's opacity; the original never limits it to 0 to 1.
    pub alpha: f64,
}

/// The edges `pb0` to `pb4`. The default is how `load_map` leaves them:
/// `$HAoТAl` hides every shown edge (frame2.js:10639, 20532–20565) and
/// every opacity is set to 0 (10664–10665).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScreenEdges {
    /// `pb0` to `pb4`.
    pub edges: [ScreenEdge; EDGE_TOTAL],
}

impl ScreenEdges {
    /// `stage["pb"+index]`; `None` where no such clip exists and the
    /// original reads a property of `undefined`.
    fn edge(&mut self, index: f64) -> Option<&mut ScreenEdge> {
        self.edges.get_mut(slot(index)?)
    }
}

/// The edges `hurt_my_player` fades in for a hit from `direction` with
/// `power`; the loop variable is the global `hurt_i4`.
///
/// Original: block in `$1ОHоОА`, game/scripts/frame2.js:15586–15648
#[expect(clippy::float_cmp, reason = "The original compares the mode exactly")]
pub(crate) fn show_hurt_edges(state: &mut State, direction: (f64, f64), power: f64) -> Option<()> {
    let (first_soft, second_soft, strong) = MODES;
    let (soft_hit, strong_hit, spread) = HURT_FADE_IN;
    let (edges, edges_and_overlay) = EDGE_COUNTS;
    let mode = state.hurt_feedback.psychoblood_mode;
    if mode == first_soft || mode == second_soft {
        fade_in_hit_edge(state, direction, power * soft_hit)?;
        let mut edge = 0.0;
        state.hurt_feedback.hurt_i4 = ScriptValue::Number(edge);
        while edge < edges {
            let shown = state.screen_edges.edge(edge)?;
            shown.alpha += power * spread;
            shown.visible = true;
            if shown.alpha > HURT_MOST {
                shown.alpha = HURT_MOST;
            }
            edge += 1.0;
            state.hurt_feedback.hurt_i4 = ScriptValue::Number(edge);
        }
    } else if mode == strong {
        fade_in_hit_edge(state, direction, power * strong_hit)?;
        if state.screen_effects {
            let overlay = EDGE_SIDES.4;
            state.screen_edges.edge(overlay)?.alpha += power * spread;
            show_overlay(state, edges_and_overlay)?;
        } else {
            show_overlay(state, edges)?;
        }
    }
    Some(())
}

/// The edge on the side of the hit gains `amount`: the left or right one
/// where the hit is more horizontal, else the lower or upper one.
///
/// Original: blocks in `$1ОHоОА`, game/scripts/frame2.js:15588–15601, 15615–15628
fn fade_in_hit_edge(state: &mut State, direction: (f64, f64), amount: f64) -> Option<()> {
    let (horizontal, vertical) = direction;
    let (left, right, below, above, _) = EDGE_SIDES;
    if math_abs(horizontal) > math_abs(vertical) {
        if horizontal < 0.0 {
            state.screen_edges.edge(left)?.alpha += amount;
        } else {
            state.screen_edges.edge(right)?.alpha += amount;
        }
    } else if vertical < 0.0 {
        state.screen_edges.edge(above)?.alpha += amount;
    } else {
        state.screen_edges.edge(below)?.alpha += amount;
    }
    Some(())
}

/// `for(hurt_i4=0;hurt_i4<count;hurt_i4++)`: the overlay `pb4` is shown and
/// each edge is kept at most 0.9.
///
/// Original: loops in `$1ОHоОА`, game/scripts/frame2.js:15632–15637, 15641–15646
fn show_overlay(state: &mut State, count: f64) -> Option<()> {
    let overlay = EDGE_SIDES.4;
    let mut edge = 0.0;
    state.hurt_feedback.hurt_i4 = ScriptValue::Number(edge);
    while edge < count {
        state.screen_edges.edge(overlay)?.visible = true;
        let shown = state.screen_edges.edge(edge)?;
        if shown.alpha > HURT_MOST {
            shown.alpha = HURT_MOST;
        }
        edge += 1.0;
        state.hurt_feedback.hurt_i4 = ScriptValue::Number(edge);
    }
    Some(())
}

/// The game loop fades the shown edges and hides those at 0; the loop
/// variable is the global `i4`. `None` where a shown edge with an opacity
/// above 0 reads the local player and there is none: the original throws
/// there.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41529–41590
#[expect(clippy::float_cmp, reason = "The original compares the mode exactly")]
pub(crate) fn fade_screen_edges(state: &mut State, world: &World) -> Option<()> {
    let (first_soft, second_soft, strong) = MODES;
    let (edges, edges_and_overlay) = EDGE_COUNTS;
    let mode = state.hurt_feedback.psychoblood_mode;
    if mode == first_soft || mode == second_soft {
        state.i4 = 0.0;
        while state.i4 < edges {
            fade_soft_edge(state, world)?;
            state.i4 += 1.0;
        }
    } else if mode == strong {
        state.i4 = 0.0;
        while state.i4 < edges_and_overlay {
            fade_strong_edge(state, world)?;
            state.i4 += 1.0;
        }
    }
    Some(())
}

/// One edge `i4` of the soft modes.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41542–41558
fn fade_soft_edge(state: &mut State, world: &World) -> Option<()> {
    let edge = state.i4;
    if !state.screen_edges.edge(edge)?.visible {
        return Some(());
    }
    if state.screen_edges.edge(edge)?.alpha > 0.0 {
        let player = world.mens.get(slot(state.mp_myid)?)?;
        let is_quick = player.hea / player.hmax > HEALTHY_SHARE
            || state.global_regen_speed == 0.0
            || state.global_regen_delay >= SLOW_REGEN_DELAY;
        if is_quick {
            state.screen_edges.edge(edge)?.alpha -= SOFT_FADE * state.gspeed2;
        }
        settle_edge(state, world)?;
    } else {
        state.screen_edges.edge(edge)?.visible = false;
    }
    Some(())
}

/// One edge `i4` of mode 2.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41565–41587
fn fade_strong_edge(state: &mut State, world: &World) -> Option<()> {
    let (quick, alive, below_zero) = STRONG_FADES;
    let edge = state.i4;
    if !state.screen_edges.edge(edge)?.visible {
        return Some(());
    }
    if state.screen_edges.edge(edge)?.alpha > 0.0 {
        let player = world.mens.get(slot(state.mp_myid)?)?;
        let is_quick = player.hea / player.hmax > HEALTHY_SHARE
            || ((state.global_regen_speed == 0.0 || state.global_regen_delay >= SLOW_REGEN_DELAY)
                && player.hea >= 0.0);
        let step = if is_quick {
            quick
        } else {
            alive_or_below_zero(player.hea, alive, below_zero)
        };
        state.screen_edges.edge(edge)?.alpha -= step * state.gspeed2;
        settle_edge(state, world)?;
    } else {
        state.screen_edges.edge(edge)?.visible = false;
    }
    Some(())
}

/// The slower fade of mode 2: alive at 0 health or more, else below zero.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41573–41577
fn alive_or_below_zero(health: f64, alive: f64, below_zero: f64) -> f64 {
    if health >= 0.0 {
        alive
    } else {
        below_zero
    }
}

/// A dead local player's edge goes out unless the camera watches another
/// player, and an edge stays at most 0.6.
///
/// Original: blocks in `$cHIIH`, game/scripts/frame2.js:41551–41555, 41579–41584
#[expect(clippy::float_cmp, reason = "The original compares with `!=`")]
fn settle_edge(state: &mut State, world: &World) -> Option<()> {
    let edge = state.i4;
    let player = world.mens.get(slot(state.mp_myid)?)?;
    if player.dead && state.death_cam != state.mp_myid {
        state.screen_edges.edge(edge)?.alpha = 0.0;
    }
    let shown = state.screen_edges.edge(edge)?;
    if shown.alpha > FADE_MOST {
        shown.alpha = FADE_MOST;
    }
    Some(())
}
