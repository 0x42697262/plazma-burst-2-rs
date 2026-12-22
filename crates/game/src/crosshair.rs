//! The crosshair of the cursor clip `myCursor` (frame2.js:41654–41697):
//! while the cursor shows its aiming frame, the local player's gun picks
//! which of the lines `ch1` to `ch4` show, and the gun's spread `av`
//! fades and widens them. The game loop leaves the global `mc2` at that
//! gun and `xx` at the spread, which later code reads.
use crate::atom::{World, slot};
use crate::contact::{State, Subject};

/// The cursor's aiming frame, which `$АHAАp` stops at while the local
/// player lives in a level (frame2.js:3891–3893).
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41654–41654
const AIM_FRAME: f64 = 7.0;

/// `curwea` of a character holding no gun.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41656–41656
const NO_GUN: f64 = -1.0;

/// Factor of the spread above its least that `xx` takes.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41661–41661
const SPREAD_FACTOR: f64 = 4.0;

/// The gun's `stat_cursor`: two lines, the third line, the fourth line.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41666–41676
const CURSOR_KINDS: (f64, f64, f64) = (0.0, 1.0, 2.0);

/// Opacity of the lines with a spread is `FADE / (xx + 1)`; without one
/// it is `OPAQUE`.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41689–41691
const OPACITY: (f64, f64) = (0.5, 1.0);

/// Largest `xx`, and the size of the lines at no spread.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41693–41696
const SIZE: (f64, f64) = (1.0, 0.5);

/// One line of the crosshair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrosshairLine {
    /// The line is shown, `visible`.
    pub visible: bool,
    /// Its opacity, `alpha`.
    pub alpha: f64,
    /// Its `scaleX`.
    pub scale_x: f64,
    /// Its `scaleY`.
    pub scale_y: f64,
}

impl Default for CrosshairLine {
    /// A display object starts shown and opaque at its own size
    /// (game/scripts/flash.js:666, 695).
    fn default() -> Self {
        Self {
            visible: true,
            alpha: 1.0,
            scale_x: 1.0,
            scale_y: 1.0,
        }
    }
}

/// The cursor clip as far as the game loop reads and writes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crosshair {
    /// `myCursor.currentFrame`, which the mouse handler `$АHAАp`
    /// (frame2.js:3871–3893) and the menus set: an input of the frame.
    pub current_frame: f64,
    /// `ch1` to `ch4`.
    pub lines: [CrosshairLine; 4],
}

impl Default for Crosshair {
    /// A clip starts at its first frame.
    fn default() -> Self {
        Self {
            current_frame: 1.0,
            lines: [CrosshairLine::default(); 4],
        }
    }
}

/// The lines of the local player's gun, their opacity and size; `xx` is
/// the gun's spread and `mc2` the gun. Returns whether the cursor shows
/// its aiming frame, inside which the tooltips follow (41699–41884).
/// `None` where the local player or its gun is missing and the original
/// throws.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41654–41697
#[expect(
    clippy::float_cmp,
    clippy::if_not_else,
    reason = "Keep the original exact comparisons and branch order"
)]
pub fn update_crosshair(state: &mut State, world: &World) -> Option<bool> {
    if state.crosshair.current_frame != AIM_FRAME {
        return Some(false);
    }
    let held = world.mens.get(slot(state.mp_myid)?)?.curwea;
    if held != NO_GUN {
        let index = slot(held)?;
        state.mc2 = Some(Subject::Gun(index));
        let gun = world.guns.get(index)?;
        if gun.clip.stat_averange_min != gun.clip.stat_averange_max {
            state.xx = (gun.av - gun.clip.stat_averange_min) * SPREAD_FACTOR;
        }
        show_lines(state, gun.clip.stat_cursor);
    } else {
        set_shown(state, [false, false, false, true]);
    }
    let (fade, opaque) = OPACITY;
    let alpha = if state.xx > 0.0 {
        fade / (state.xx + 1.0)
    } else {
        opaque
    };
    for line in &mut state.crosshair.lines {
        line.alpha = alpha;
    }
    let (largest, least) = SIZE;
    if state.xx > largest {
        state.xx = largest;
    }
    let size = state.xx * state.xx + least;
    let [first, second, third, fourth] = &mut state.crosshair.lines;
    third.scale_y = size;
    fourth.scale_y = size;
    fourth.scale_x = size;
    third.scale_x = size;
    second.scale_x = size;
    first.scale_x = size;
    Some(true)
}

/// The lines a gun's `stat_cursor` shows; another value leaves them.
///
/// Original: blocks in `$cHIIH`, game/scripts/frame2.js:41666–41680
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn show_lines(state: &mut State, kind: f64) {
    let (two_lines, third_line, fourth_line) = CURSOR_KINDS;
    if kind == two_lines {
        set_shown(state, [true, true, false, false]);
    }
    if kind == third_line {
        set_shown(state, [false, false, true, false]);
    }
    if kind == fourth_line {
        set_shown(state, [false, false, false, true]);
    }
}

/// `visible` of `ch1` to `ch4`. The original's chained assignments set
/// each to the same value, so the order among them changes nothing.
fn set_shown(state: &mut State, shown: [bool; 4]) {
    for (line, visible) in state.crosshair.lines.iter_mut().zip(shown) {
        line.visible = visible;
    }
}
