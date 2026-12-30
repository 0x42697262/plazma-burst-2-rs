//! The health bar the page gives a character's clip (`HUD.CreateGUI`
//! for a character, not a vehicle): the clip `gui` draws a black
//! trapezoid 58.5 units wide and 4 high, its top edge at -1, stroked one
//! unit wide, through a precached graphics ([`outline`]); its first child
//! draws the fill, a graphics that does not precache ([`draw_bar`]):
//! clipped to the trapezoid, a vertical gradient from y -1 to 7 fills the
//! share of the bar's width the bar keeps.
//!
//! The bar keeps a new share only when it changes the bar's width in
//! whole pixels of the render scale (`HUD.changes_width`), and only
//! while the clip is visible ([`GuiState::set_share`]); the game sends
//! the share and the fading of a dead character's bar
//! ([`GuiState::update`]). Each time the bar keeps a share, and at each
//! frame change of the clip ([`GuiState::set_frame`]), the page redraws
//! the fill: its colors are taken then, at frame 2 (a damage over time)
//! alternating by `fps_now` at that moment ([`GuiState::redraw`]).
//!
//! Above full health (a share above 1) or at a share that is not a
//! number, three dots of one unit follow the fill, black or red: one
//! path of three rectangles, which is not convex.
//!
//! The name label `txt1` is a child of the clip that the characters'
//! clips draw ([`crate::desktop::game::display::characters`]); the info
//! label `txt2` never gets a text and draws nothing (see there).
use crate::desktop::game::display::paths::{
    LinearGradient, Paint, Target, clip_polygon, fill_contours, fill_polygon, stroke_hairline,
};
use crate::desktop::game::display::{Context, Matrix};
use num_traits::ToPrimitive;
use tiny_skia::Pixmap;

/// Half the bar's width, `w`.
const HALF_WIDTH: f64 = 29.25;

/// The bar's height, `h`.
const HEIGHT: f64 = 4.0;

/// The bar's top, `y`.
const TOP: f64 = -1.0;

/// The frame's stroke width, `outline`.
const OUTLINE: f64 = 1.0;

/// The gradient's line, `createLinearGradient(0, -1, 0, 7, …)`.
const GRADIENT_LINE: ((f32, f32), (f32, f32)) = ((0.0, -1.0), (0.0, 7.0));

/// A character's colors, `#FF0000` and `#990000`.
const COLORS: [[u8; 3]; 2] = [[0xFF, 0x00, 0x00], [0x99, 0x00, 0x00]];

/// Frame 2's colors while `fps_now % 250 < 125` (`#00FF09`, `#009905`),
/// then the others (`#00C206`, `#016D04`).
const DAMAGE_COLORS: [[[u8; 3]; 2]; 2] = [
    [[0x00, 0xFF, 0x09], [0x00, 0x99, 0x05]],
    [[0x00, 0xC2, 0x06], [0x01, 0x6D, 0x04]],
];

/// The period of frame 2's colors in `fps_now` and its first half.
const DAMAGE_PERIOD: (f64, f64) = (250.0, 125.0);

/// The frame of the clip while a damage over time runs.
const DAMAGE_FRAME: f64 = 2.0;

/// The dots' color at a share that is not a number, `#ff0000`.
const NOT_A_NUMBER_DOTS: [u8; 3] = [0xFF, 0x00, 0x00];

/// The dots: their side, how far the first's left side is from the
/// bar's right end, how far apart they are, and how far below its top.
const DOTS: (f64, f64, f64, f64) = (1.0, 5.0, 2.0, 1.5);

/// The share a bar's width stops growing at.
const SHARE_LIMIT: f64 = 1.1;

/// How much a dead character's bar fades a tick, times `gspeed`.
const FADE_STEP: f64 = 0.1;

/// The trapezoid of the frame and the clip: `(-w, y)`, `(w, y)`,
/// `(w-h, y+h)`, `(-w+h, y+h)`.
const fn corners() -> [(f64, f64); 4] {
    [
        (-HALF_WIDTH, TOP),
        (HALF_WIDTH, TOP),
        (HALF_WIDTH - HEIGHT, TOP + HEIGHT),
        (-HALF_WIDTH + HEIGHT, TOP + HEIGHT),
    ]
}

/// `points` in single precision, as the canvas's path keeps them.
fn single(points: &[(f64, f64)]) -> Option<Vec<(f32, f32)>> {
    points
        .iter()
        .map(|(horizontal, vertical)| Some((horizontal.to_f32()?, vertical.to_f32()?)))
        .collect()
}

/// The frame's precached canvas and the place it is drawn at
/// (`drawImage(canvas, x1 - outline, y1 - outline)`): the graphics'
/// bounds from `(0, 0, 0, 0)` widened by its points, floored and ceiled,
/// and its outline of 1 around them (`UpdateBitmapIfNeeded`); the
/// trapezoid filled black, then stroked. `None` where the canvas cannot
/// be made.
pub(crate) fn outline() -> Option<(Pixmap, (f64, f64))> {
    let points = corners();
    let (left, top, right, bottom) = points.iter().fold(
        (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64),
        |(left, top, right, bottom), (horizontal, vertical)| {
            (
                left.min(*horizontal),
                top.min(*vertical),
                right.max(*horizontal),
                bottom.max(*vertical),
            )
        },
    );
    let (left, top, right, bottom) = (left.floor(), top.floor(), right.ceil(), bottom.ceil());
    let width = (right - left + OUTLINE * 2.0).max(1.0).to_u32()?;
    let height = (bottom - top + OUTLINE * 2.0).max(1.0).to_u32()?;
    let mut canvas = Pixmap::new(width, height)?;
    let path = single(&points)?;
    let mut target = Target {
        canvas: &mut canvas,
        matrix: Matrix::IDENTITY.translate(-left + OUTLINE, -top + OUTLINE),
        alpha: 1.0,
    };
    fill_polygon(&mut target, &path, None, &Paint::Black)?;
    stroke_hairline(&mut target, &path)?;
    Some((canvas, (left - OUTLINE, top - OUTLINE)))
}

/// The fill of a bar keeping `share`, redrawn in `colors`, drawn into
/// `canvas` under `context` (`gui.h.redraw`): the context clipped to the
/// trapezoid, the gradient of the colors filling
/// `rect(-w, y, w*2*share, h)`.
pub(crate) fn draw_bar(
    canvas: &mut Pixmap,
    context: Context,
    (share, colors): (f64, [[u8; 3]; 2]),
) -> Option<()> {
    let Some(clip) = clip_polygon(canvas, context.matrix, &single(&corners())?) else {
        return Some(());
    };
    let mut target = Target {
        canvas,
        matrix: context.matrix,
        alpha: context.alpha,
    };
    let (left, top) = ((-HALF_WIDTH).to_f32()?, TOP.to_f32()?);
    let width = (HALF_WIDTH * 2.0 * share).to_f32()?;
    let height = HEIGHT.to_f32()?;
    let is_drawn = width.is_finite() && !(width == 0.0 && height == 0.0);
    if is_drawn {
        let paint = Paint::Linear(LinearGradient {
            start: GRADIENT_LINE.0,
            end: GRADIENT_LINE.1,
            colors,
        });
        fill_polygon(
            &mut target,
            &rectangle_points((left, top, width, height)),
            Some(&clip),
            &paint,
        )?;
    }
    if share.is_nan() || share > 1.0 {
        draw_dots(&mut target, share)?;
    }
    Some(())
}

/// `AddRect` of `(x, y, width, height)` in single precision.
fn rectangle_points((left, top, width, height): (f32, f32, f32, f32)) -> [(f32, f32); 4] {
    [
        (left, top),
        (left + width, top),
        (left + width, top + height),
        (left, top + height),
    ]
}

/// The three dots after the fill: red at a share that is not a number,
/// else black, `drawRect(w - 5 - 2*i, y + 1.5, 1, 1)` for `i` from 0
/// to 2, filled as one path.
fn draw_dots(target: &mut Target<'_>, share: f64) -> Option<()> {
    let (side, inset, gap, drop) = DOTS;
    let paint = if share.is_nan() {
        Paint::Solid(NOT_A_NUMBER_DOTS)
    } else {
        Paint::Black
    };
    let mut contours = Vec::new();
    for step in [0.0, 1.0, 2.0] {
        let left = (HALF_WIDTH - inset - gap * step).to_f32()?;
        let top = (TOP + drop).to_f32()?;
        contours.push(rectangle_points((left, top, side.to_f32()?, side.to_f32()?)).to_vec());
    }
    fill_contours(target, &contours, &paint)
}

/// `drawRect(-w, y, w*2*share, h)` of the fill, which widens the bar
/// graphics' bounds.
pub(crate) fn bar_rectangle(share: f64) -> (f64, f64, f64, f64) {
    (-HALF_WIDTH, TOP, HALF_WIDTH * 2.0 * share, HEIGHT)
}

/// The fill's colors at clip frame `frame` and `fps_now`.
fn fill_colors(frame: f64, fps_now: f64) -> [[u8; 3]; 2] {
    let is_damaged = frame == DAMAGE_FRAME;
    if is_damaged {
        damage_colors(fps_now)
    } else {
        COLORS
    }
}

/// Frame 2's colors at `fps_now`.
fn damage_colors(fps_now: f64) -> [[u8; 3]; 2] {
    let (period, half) = DAMAGE_PERIOD;
    let [first, second] = DAMAGE_COLORS;
    if fps_now % period < half {
        first
    } else {
        second
    }
}

/// `Math.min` of two numbers: not a number where either is not.
fn script_min(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        return f64::NAN;
    }
    first.min(second)
}

/// `Math.max` of two numbers: not a number where either is not.
fn script_max(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        return f64::NAN;
    }
    first.max(second)
}

/// `HUD.changes_width`: whether a bar `width` wide in whole pixels of
/// `render_scale` differs between the share it keeps and a new one.
#[expect(clippy::float_cmp, reason = "The page compares with `!==`")]
fn changes_width(kept: f64, new: f64, (width, render_scale): (f64, f64)) -> bool {
    let kept_pixels = script_max(
        0.0,
        (width * render_scale * script_min(kept, SHARE_LIMIT)).ceil(),
    );
    let new_pixels = (width * render_scale * script_min(new, SHARE_LIMIT)).ceil();
    kept_pixels != new_pixels
}

/// What a character's `gui` clip keeps between the page's events.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GuiState {
    /// `gui.visible`.
    pub(crate) visible: bool,
    /// `gui.alpha`.
    pub(crate) alpha: f64,
    /// `gui.currentFrame`.
    pub(crate) frame: f64,
    /// The share the bar keeps, `gui.props` behind `gui.h.scaleX`.
    pub(crate) share: f64,
    /// The colors of the fill's last redraw.
    pub(crate) colors: [[u8; 3]; 2],
}

impl Default for GuiState {
    /// A new clip: visible, opaque, at frame 1, and its bar at the share
    /// 1 that `gui.h.scaleX = 1` gives it.
    fn default() -> Self {
        Self {
            visible: true,
            alpha: 1.0,
            frame: 1.0,
            share: 1.0,
            colors: COLORS,
        }
    }
}

impl GuiState {
    /// The setter of `gui.h.scaleX` at `render_scale`, redrawing at
    /// `fps_now` when it keeps the share.
    pub(crate) fn set_share(&mut self, new: f64, (render_scale, fps_now): (f64, f64)) {
        if self.visible && changes_width(self.share, new, (HALF_WIDTH * 2.0, render_scale)) {
            self.share = new;
            self.redraw(fps_now);
        }
    }

    /// `gotoAndStop(frame)` and the clip's `_onFrameChanged`: the fill is
    /// redrawn at `fps_now`.
    pub(crate) fn set_frame(&mut self, frame: f64, fps_now: f64) {
        self.frame = frame;
        self.redraw(fps_now);
    }

    /// `gui.h.redraw`'s colors: frame 2's pair of the moment `fps_now`,
    /// else the character's.
    pub(crate) fn redraw(&mut self, fps_now: f64) {
        self.colors = fill_colors(self.frame, fps_now);
    }

    /// The game's update of the bar while it is visible: the share of
    /// health (1.1 above full) while `real_hea` is above 0; else the bar
    /// empties and fades by 0.1 times `gspeed`, then hides. `clock` is the
    /// render scale and `fps_now`.
    pub(crate) fn update(&mut self, health: (f64, f64, f64), gspeed: f64, clock: (f64, f64)) {
        let (real_hea, hea, hmax) = health;
        if !self.visible {
            return;
        }
        if real_hea > 0.0 {
            let share = if hea > hmax {
                SHARE_LIMIT
            } else {
                hea / hmax
            };
            self.set_share(share, clock);
        } else if self.alpha > 0.0 {
            self.set_share(0.0, clock);
            self.alpha -= FADE_STEP * gspeed;
        } else {
            self.visible = false;
        }
    }
}
