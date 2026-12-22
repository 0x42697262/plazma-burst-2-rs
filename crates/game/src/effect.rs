//! The writes of `effect` (`$р00Ap`, frame2.js:6101–6670) that are read
//! outside the display, for the kinetic spark. `effect` first sets the
//! global `ok2` to whether its point lies within 150 units of the screen
//! (6103–6105), and a shown effect draws random numbers for its clip; its
//! slots `ef` and `nextef` and its clips are the display's, which receives
//! [`crate::contact::Event::Effect`].
use crate::contact::{Events, State};

/// Margin around the screen within which an effect is shown.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6104–6104
const SCREEN_MARGIN: f64 = 150.0;

/// Effect kind of the kinetic spark (`eff_cinetic`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6384–6384
pub(crate) const CINETIC_EFFECT: f64 = 13.0;

/// `effect(x, y, 13, 0, 0)`: `ok2` holds whether the point is near the
/// screen, a shown spark draws its rotation (frame2.js:6395), and the
/// display receives the effect. A spark sets no speed (its `$eрlсe` is 0,
/// 6391), so it draws nothing more. `None` where a draw is missing.
///
/// Original: `$р00Ap` with kind 13, game/scripts/frame2.js:6101–6670
pub(crate) fn show_cinetic_effect(
    state: &mut State,
    events: &mut Events,
    horizontal: f64,
    vertical: f64,
) -> Option<()> {
    let left = -state.game_horizontal / state.game_scale;
    let top = -state.game_vertical / state.game_scale;
    state.ok2 = false;
    if horizontal > left - SCREEN_MARGIN
        && horizontal < left + state.screen_x / state.game_scale + SCREEN_MARGIN
        && vertical > top - SCREEN_MARGIN
        && vertical < top + state.screen_y / state.game_scale + SCREEN_MARGIN
    {
        state.ok2 = true;
    }
    if state.ok2 {
        state.random()?;
    }
    events.effect(horizontal, vertical, CINETIC_EFFECT, 0.0, 0.0);
    Some(())
}
