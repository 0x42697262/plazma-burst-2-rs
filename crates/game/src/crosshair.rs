//! The crosshair of the cursor clip `myCursor` (frame2.js:41654–41697):
//! while the cursor shows its aiming frame, the local player's gun picks
//! which of the lines `ch1` to `ch4` show, and the gun's spread `av`
//! fades and widens them. The game loop leaves the global `mc2` at that
//! gun and `xx` at the spread, which later code reads.
use crate::atom::{World, slot};
use crate::contact::{State, Subject, js_max, js_min};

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

/// The crosshair frames of the cursor's clip that the setters of `ch1`,
/// `ch3` and `ch4` show (game/scripts/ui.js:538–541).
///
/// Original: literals in `myCursor`, game/scripts/ui.js:538–541
const LINE_FRAMES: (f64, f64, f64) = (9.0, 8.0, 7.0);

/// Lowest frame of a clip.
///
/// Original: literal in `MovieClip.gotoAndStop`, game/scripts/flash.js:1011–1011
const FIRST_FRAME: f64 = 1.0;

/// The parts `myCursor.init` tries for the cursor's clip, in order
/// (`$T0HOе`, `$МecоM`, `$еM0оО`).
///
/// Original: literals in `init`, game/scripts/ui.js:427–427
const CURSOR_PARTS: [&str; 3] = ["curr v2", "curr", "myCursor"];

/// The cursor's frame count: `myCursor.init` installs the frame logic of
/// the first of [`CURSOR_PARTS`] that is loaded, which sets `totalFrames`
/// to its frame count. The page throws at start where none is; the
/// sprite sheets hold `myCursor` (`tools/oracle/sprite-frames.test.ts`),
/// so a new clip's 30 is never kept.
///
/// Original: block in `init`, game/scripts/ui.js:427–427
fn cursor_frames() -> f64 {
    CURSOR_PARTS
        .iter()
        .find_map(|part| crate::sprite_sheet::part_frames(part))
        .unwrap_or(crate::sprite_sheet::DEFAULT_TOTAL_FRAMES)
}

/// The cursor's clip `myCursor._sprite`, as far as the crosshair's
/// setters change it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CursorSprite {
    /// `currentFrame`.
    pub current_frame: f64,
    /// `totalFrames`, which `gotoAndStop` keeps the frame within.
    pub total_frames: f64,
    /// `alpha`.
    pub alpha: f64,
    /// `scaleX`.
    pub scale_x: f64,
    /// `scaleY`.
    pub scale_y: f64,
}

impl Default for CursorSprite {
    /// A clip starts at its first frame, opaque, at its own size.
    fn default() -> Self {
        Self {
            current_frame: FIRST_FRAME,
            total_frames: cursor_frames(),
            alpha: 1.0,
            scale_x: 1.0,
            scale_y: 1.0,
        }
    }
}

impl CursorSprite {
    /// `gotoAndStop` with a frame number; the frame change's display
    /// callback is not part of the simulation.
    ///
    /// Original: `MovieClip.gotoAndStop`, game/scripts/flash.js:1011–1015
    pub(crate) fn go_to_and_stop(&mut self, frame: f64) {
        self.current_frame = js_max(FIRST_FRAME, js_min(self.total_frames, frame));
    }
}

/// The data fields of one line object `ch1` to `ch4`. Only `ch2` is a
/// plain object (ui.js:539) whose `visible`, `alpha` and `scaleX` are
/// data; the others answer those through setters on the cursor's clip,
/// and every line holds `scaleY` as data.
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
    /// The cursor's clip `_sprite`.
    pub sprite: CursorSprite,
    /// `myCursor.$cAIpIH`, the opacity `myCursor.alpha` sets: 1 where it
    /// is declared (ui.js:478).
    pub alpha: f64,
    /// `myCursor.$OрАlTо`, the cursor animates: `true` from the
    /// `myCursor.gotoAndPlay(1)` of frame2.js:3798, `false` after a
    /// `gotoAndStop` (ui.js:520), `true` after a `gotoAndPlay` (532).
    pub is_playing: bool,
}

impl Default for Crosshair {
    /// A clip starts at its first frame.
    fn default() -> Self {
        Self {
            current_frame: 1.0,
            lines: [CrosshairLine::default(); 4],
            sprite: CursorSprite::default(),
            alpha: 1.0,
            is_playing: true,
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
        show_fourth_line(state);
    }
    let (fade, opaque) = OPACITY;
    let alpha = if state.xx > 0.0 {
        fade / (state.xx + 1.0)
    } else {
        opaque
    };
    let crosshair = &mut state.crosshair;
    set_sprite_alpha(crosshair, alpha);
    set_sprite_alpha(crosshair, alpha);
    crosshair.lines[1].alpha = alpha;
    set_sprite_alpha(crosshair, alpha);
    let (largest, least) = SIZE;
    if state.xx > largest {
        state.xx = largest;
    }
    let size = state.xx * state.xx + least;
    let crosshair = &mut state.crosshair;
    crosshair.lines[3].scale_y = size;
    crosshair.lines[2].scale_y = size;
    set_sprite_scale(crosshair, size);
    set_sprite_scale(crosshair, size);
    crosshair.lines[1].scale_x = size;
    set_sprite_scale(crosshair, size);
    Some(true)
}

/// The lines a gun's `stat_cursor` shows; another value leaves them.
/// A chained assignment `a.visible=b.visible=v` sets `b` first.
///
/// Original: blocks in `$cHIIH`, game/scripts/frame2.js:41666–41680
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn show_lines(state: &mut State, kind: f64) {
    let (two_lines, third_line, fourth_line) = CURSOR_KINDS;
    let crosshair = &mut state.crosshair;
    if kind == two_lines {
        crosshair.lines[1].visible = true;
        show_line(crosshair, LINE_FRAMES.0, true);
        show_line(crosshair, LINE_FRAMES.2, false);
        show_line(crosshair, LINE_FRAMES.1, false);
    }
    if kind == third_line {
        show_line(crosshair, LINE_FRAMES.2, false);
        crosshair.lines[1].visible = false;
        show_line(crosshair, LINE_FRAMES.0, false);
        show_line(crosshair, LINE_FRAMES.1, true);
    }
    if kind == fourth_line {
        show_fourth_line(state);
    }
}

/// `ch1.visible=ch2.visible=ch3.visible=false; ch4.visible=true`.
///
/// Original: blocks in `$cHIIH`, game/scripts/frame2.js:41673–41676, 41683–41684
fn show_fourth_line(state: &mut State) {
    let crosshair = &mut state.crosshair;
    show_line(crosshair, LINE_FRAMES.1, false);
    crosshair.lines[1].visible = false;
    show_line(crosshair, LINE_FRAMES.0, false);
    show_line(crosshair, LINE_FRAMES.2, true);
}

/// The `visible` setter of `ch1`, `ch3` or `ch4`: showing the line moves
/// the cursor's clip to its frame; hiding it does nothing.
///
/// Original: setters of `myCursor.ch1`, `ch3`, `ch4`, game/scripts/ui.js:538–541
fn show_line(crosshair: &mut Crosshair, frame: f64, shown: bool) {
    if shown {
        crosshair.sprite.go_to_and_stop(frame);
    }
}

/// The `alpha` setter of `ch1`, `ch3` or `ch4`: the clip's opacity is the
/// line's times the cursor's.
///
/// Original: setters of `myCursor.ch1`, `ch3`, `ch4`, game/scripts/ui.js:538–541
fn set_sprite_alpha(crosshair: &mut Crosshair, alpha: f64) {
    crosshair.sprite.alpha = alpha * crosshair.alpha;
}

/// The `scaleX` setter of `ch1`, `ch3` or `ch4`: the clip takes the size
/// on both axes.
///
/// Original: setters of `myCursor.ch1`, `ch3`, `ch4`, game/scripts/ui.js:538–541
fn set_sprite_scale(crosshair: &mut Crosshair, size: f64) {
    crosshair.sprite.scale_y = size;
    crosshair.sprite.scale_x = size;
}
