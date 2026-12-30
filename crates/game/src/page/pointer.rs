//! The stage's place in the window and the pointer.
//!
//! The page draws the 800 × 400 stage on a canvas it scales into the
//! window, centred ([`Layout::resize`], the window's `resize` handler).
//! The pointer's `pointermove` handler only keeps the page position
//! ([`Pointer::move_to`]); the game's `mouseX` and `mouseY` are computed
//! from it, and the stage's mouse move listeners run, when a tick or a
//! drawing starts ([`apply_mouse_move`]).
use crate::contact::{State, js_min};
use pb2_js_number::js_floor;

/// The stage's width in its own units.
pub const STAGE_WIDTH: f64 = 800.0;

/// The stage's height in its own units.
pub const STAGE_HEIGHT: f64 = 400.0;

/// Half of a length.
const HALF: f64 = 2.0;

/// `RENDER_RESOLUTION` values that draw at a fixed scale.
const FIXED_RESOLUTIONS: (f64, f64) = (1.0, 2.0);

/// Where the stage is in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The canvas's pixels per stage unit: 2 where it is declared.
    pub render_scale: f64,
    /// The canvas's displayed size per canvas pixel: 0.5 where it is
    /// declared.
    pub display_scale: f64,
    /// The canvas's left edge in the window: 0 where it is declared.
    pub left: f64,
    /// The canvas's top edge in the window: 0 where it is declared.
    pub top: f64,
    /// The canvas's width in its pixels, a whole number.
    pub canvas_width: f64,
    /// The canvas's height in its pixels, a whole number.
    pub canvas_height: f64,
    /// `window.innerWidth` and `window.innerHeight` at the last resize,
    /// which the game's own call of the handler reads again: 0 before
    /// the first.
    pub inner_size: (f64, f64),
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            render_scale: DECLARED_RENDER_SCALE,
            display_scale: DECLARED_DISPLAY_SCALE,
            left: 0.0,
            top: 0.0,
            canvas_width: DECLARED_CANVAS.0,
            canvas_height: DECLARED_CANVAS.1,
            inner_size: (0.0, 0.0),
        }
    }
}

/// The render scale where it is declared.
const DECLARED_RENDER_SCALE: f64 = 2.0;

/// The display scale where it is declared.
const DECLARED_DISPLAY_SCALE: f64 = 0.5;

/// The canvas's size before the first resize: the page's canvas element
/// has no size attributes, which gives it 300 × 150 pixels.
const DECLARED_CANVAS: (f64, f64) = (300.0, 150.0);

impl Layout {
    /// The window's `resize` handler: the canvas is `RENDER_RESOLUTION`
    /// times the stage (or as wide as the window), shown as large as the
    /// window holds at the stage's proportions, centred.
    ///
    /// # Incomplete
    /// The canvas's and overlays' style (their CSS transform and place)
    /// and its image smoothing are the host's: display only.
    #[expect(clippy::float_cmp, reason = "The original compares with `===`")]
    pub fn resize(
        &mut self,
        render_resolution: crate::page::settings::RenderResolution,
        inner_width: f64,
        inner_height: f64,
    ) {
        self.inner_size = (inner_width, inner_height);
        let (single, double) = FIXED_RESOLUTIONS;
        self.render_scale = match render_resolution.0 {
            resolution if resolution == single => single,
            resolution if resolution == double => double,
            _ => inner_width / STAGE_WIDTH,
        };
        let width = STAGE_WIDTH * self.render_scale;
        self.display_scale = js_min(inner_width / width, inner_height / (width / HALF));
        self.canvas_width = canvas_size(width);
        self.canvas_height = canvas_size(width / HALF);
        self.left = inner_width / HALF - self.canvas_width * self.display_scale / HALF;
        self.top = inner_height / HALF - self.canvas_height * self.display_scale / HALF;
    }

    /// The stage position of the window position `(horizontal, vertical)`,
    /// not limited to the stage.
    #[must_use]
    pub fn to_stage(&self, horizontal: f64, vertical: f64) -> (f64, f64) {
        (
            (horizontal - self.left) / self.canvas_width * STAGE_WIDTH / self.display_scale,
            (vertical - self.top) / self.canvas_width * STAGE_WIDTH / self.display_scale,
        )
    }
}

/// A canvas size attribute set to `value`: the attribute is a whole
/// number, the value truncated.
fn canvas_size(value: f64) -> f64 {
    js_floor(value)
}

/// The pointer as the page keeps it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    /// The pointer's last page position: 0 where it is declared.
    pub page_position: (f64, f64),
    /// The pointer moved since the game last took its position: `true`
    /// where it is declared.
    pub has_moved: bool,
    /// The game's `mouseX` and `mouseY`, the stage's mouse position: 0
    /// where they are declared.
    pub stage_mouse: (f64, f64),
}

impl Default for Pointer {
    fn default() -> Self {
        Self {
            page_position: (0.0, 0.0),
            has_moved: true,
            stage_mouse: (0.0, 0.0),
        }
    }
}

impl Pointer {
    /// The `pointermove` handler of the page's body, without a locked
    /// pointer: the page position is kept for the next tick or drawing.
    ///
    /// # Incomplete
    /// With the pointer locked (`LOCK_CURSOR`), the handler moves the kept
    /// position by the event's movement times `CURSOR_SENSITIVITY` within
    /// the body; no host locks the pointer.
    pub fn move_to(&mut self, page_horizontal: f64, page_vertical: f64) {
        self.page_position = (page_horizontal, page_vertical);
        self.has_moved = true;
    }
}

/// The page's mouse move dispatch, run where a tick or a drawing starts:
/// where the pointer moved, the stage mouse position is computed from the
/// kept page position, limited to the stage, and the stage's mouse move
/// listeners run (the game's `mouseMoveHandler`). The limits compare as
/// the original's `<` and `>` do: a NaN stays NaN.
///
/// A clip's mouse listeners added or shown or hidden
/// ([`State::schedule_mouse_move_event`]) count as a move.
pub fn apply_mouse_move(pointer: &mut Pointer, layout: &Layout, state: &mut State) {
    if state.schedule_mouse_move_event {
        state.schedule_mouse_move_event = false;
        pointer.has_moved = true;
    }
    if !pointer.has_moved {
        return;
    }
    pointer.has_moved = false;
    let (page_horizontal, page_vertical) = pointer.page_position;
    let (horizontal, vertical) = layout.to_stage(page_horizontal, page_vertical);
    pointer.stage_mouse = (
        horizontal.clamp(0.0, STAGE_WIDTH),
        vertical.clamp(0.0, STAGE_HEIGHT),
    );
    crate::key_handlers::mouse_move(state);
}
