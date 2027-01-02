//! Shared UI primitives for in-match panels and menus: solid rectangles,
//! panels, buttons, scroll containers, title bars, and cached text
//! fields (`EuropeExt`, `DejaVuSansMono`, `Arial`, `Roboto`).
use crate::desktop::game::display::text::field::Align;
use crate::desktop::game::display::{Clip, DrawImage, Operation, ShapeGradient, ShapeRectangle};
use std::collections::BTreeMap;

/// Text quality scale (`SpriteSheets.text_quality_scale`).
pub(crate) const TEXT_QUALITY_SCALE: f64 = 3.0;

/// Inverse text quality scale (`1 / text_quality_scale`).
pub(crate) const TEXT_SCALE: f64 = 1.0 / 3.0;

/// Default scroll bar width in stage units.
pub(crate) const SCROLLBAR_WIDTH: f64 = 8.0;

/// Scroll container horizontal clip left outset.
const SCROLL_CLIP_OUTSET: f64 = 5.0;

/// Outline width for stroked buttons and panels.
const STROKE_WIDTH: f64 = 1.0;

/// Label baseline factor (`Math.round(fontSize / 2 * 0.8)`).
const BASELINE_FACTOR: (f64, f64) = (2.0, 0.8);

/// Button caption vertical offset (`h / 2 + 4` for standard buttons).
const BUTTON_CAPTION_OFFSET: f64 = 4.0;

/// Half divisor.
const HALF: f64 = 2.0;

/// Standard title bar origin `(18, 19)` and dimensions `(549, 21)`.
const TITLE_BAR_RECT: (f64, f64, f64, f64) = (18.0, 19.0, 549.0, 21.0);

/// Title bar horizontal gradient colors (`#66CCFF68` to `#66CCFF00`).
const TITLE_BAR_GRADIENT: [[u8; 4]; 2] = [[0x66, 0xCC, 0xFF, 0x68], [0x66, 0xCC, 0xFF, 0x00]];

/// Title bar text offset `(7, 10)` and size/spacing `(12, 2)`.
const TITLE_BAR_TEXT: ((f64, f64), f64, f64) = ((7.0, 10.0), 12.0, 2.0);

/// Default `EuropeExt` title text color (`#EEF9FF`).
pub(crate) const COLOR_TITLE: [u8; 4] = [0xEE, 0xF9, 0xFF, 0xFF];

/// Default blue button text color (`#88D0FF`).
pub(crate) const COLOR_BLUE_TEXT: [u8; 4] = [0x88, 0xD0, 0xFF, 0xFF];

/// Pure white (`#FFFFFF`).
pub(crate) const COLOR_WHITE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// Panel fill colors.
const PANEL_WINDOW_FILL: [u8; 4] = [0x0E, 0x22, 0x36, 0xE5];
const PANEL_DARK_FILL: [u8; 4] = [0x00, 0x00, 0x00, 0xD9];
const PANEL_BORDERED_FILL: [u8; 4] = [0x00, 0x00, 0x00, 0xB3];
const PANEL_BORDER_STROKE: [u8; 4] = [0x00, 0x00, 0x00, 0xFF];
const PANEL_TRANSPARENT: [u8; 4] = [0x00, 0x00, 0x00, 0x00];

/// Standard blue button fills `[idle, hover, active]`.
const BLUE_FILLS: [[u8; 4]; 3] = [
    [0x01, 0x01, 0x01, 0x19],
    [0x00, 0xB3, 0xFF, 0x4C],
    [0x00, 0xB3, 0xFF, 0x75],
];

/// Standard blue button strokes `[idle, hover, active]`.
const BLUE_STROKES: [[u8; 4]; 3] = [
    [0x3C, 0x9D, 0xFF, 0x4C],
    [0x3C, 0x9D, 0xFF, 0xFF],
    [0x3C, 0x9D, 0xFF, 0xFF],
];

/// Red danger button fills `[idle, hover, active]`.
const RED_FILLS: [[u8; 4]; 3] = [
    [0x00, 0x00, 0x00, 0x19],
    [0xFF, 0x00, 0x00, 0x4D],
    [0xFF, 0x00, 0x00, 0x76],
];

/// Red danger button strokes `[idle, hover, active]`.
const RED_STROKES: [[u8; 4]; 3] = [
    [0xFF, 0x00, 0x00, 0x5F],
    [0xFF, 0x00, 0x00, 0xFF],
    [0xFF, 0x00, 0x00, 0xFF],
];

/// Scoreboard row fills `[normal, self, teammate]`.
const SCORE_ROW_FILLS: [[u8; 4]; 3] = [
    [0x00, 0x00, 0x00, 0x00],
    [0xFF, 0xFF, 0xFF, 0x26],
    [0xFF, 0xFF, 0xFF, 0x13],
];

/// Dark option button fills `[unselected, selected, pressed]`.
const OPTION_DARK_FILLS: [[u8; 4]; 3] = [
    [0x1E, 0x1E, 0x1E, 0xFF],
    [0x33, 0x33, 0x33, 0xFF],
    [0x00, 0xFF, 0x00, 0xFF],
];

/// Blue-tinted option button fills `[unselected, selected, pressed]`.
const OPTION_BLUE_FILLS: [[u8; 4]; 3] = [
    [0x00, 0x00, 0x00, 0x88],
    [0x2A, 0x35, 0x4A, 0xFF],
    [0x00, 0xFF, 0x00, 0xFF],
];

/// Font family of a UI text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[expect(dead_code, reason = "Shared font catalog for panels and menu screens")]
pub(crate) enum UiFont {
    /// `EuropeExt`.
    EuropeExt,
    /// `DejaVuSansMono`.
    Mono,
    /// `Arial` (system or fallback).
    Arial,
}

/// Cache key for a precached UI text field in [`crate::desktop::game::display::stage::Stage`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct UiText {
    /// Raw text or `htmlText`.
    pub(crate) text: String,
    /// Whether `text` is parsed as `htmlText`.
    pub(crate) is_html: bool,
    /// Font family.
    pub(crate) font: UiFont,
    /// Stage font size in units (multiplied by 3 for canvas rendering), stored as bits.
    pub(crate) size_bits: u64,
    /// Stage letter spacing in units (multiplied by 3), stored as bits.
    pub(crate) letter_spacing_bits: u64,
    /// Horizontal alignment.
    pub(crate) align: Align,
    /// Default RGBA color.
    pub(crate) color: [u8; 4],
    /// Whether synthetic bold is requested (`font: "bold ..."`).
    pub(crate) bold: bool,
}

impl UiText {
    /// Construct a plain-text UI cache key.
    pub(crate) fn plain(
        text: impl Into<String>,
        font: UiFont,
        size: f64,
        align: Align,
        color: [u8; 4],
    ) -> Self {
        Self {
            text: text.into(),
            is_html: false,
            font,
            size_bits: size.to_bits(),
            letter_spacing_bits: 0.0_f64.to_bits(),
            align,
            color,
            bold: false,
        }
    }

    /// Construct an `htmlText` UI cache key.
    pub(crate) fn html(
        text: impl Into<String>,
        font: UiFont,
        size: f64,
        align: Align,
        color: [u8; 4],
    ) -> Self {
        Self {
            text: text.into(),
            is_html: true,
            font,
            size_bits: size.to_bits(),
            letter_spacing_bits: 0.0_f64.to_bits(),
            align,
            color,
            bold: false,
        }
    }

    /// Request synthetic bold styling for this text field.
    pub(crate) const fn with_bold(mut self) -> Self {
        self.bold = true;
        self
    }

    /// Set stage letter spacing in units.
    pub(crate) fn with_letter_spacing(mut self, spacing: f64) -> Self {
        self.letter_spacing_bits = spacing.to_bits();
        self
    }

    /// Font size in stage units.
    pub(crate) fn size(&self) -> f64 {
        f64::from_bits(self.size_bits)
    }

    /// Letter spacing in stage units.
    pub(crate) fn letter_spacing(&self) -> f64 {
        f64::from_bits(self.letter_spacing_bits)
    }
}

/// Visual state of a UI button (`0 = idle`, `1 = hover/selected`, `2 = active`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonState {
    /// Normal unhovered state.
    Idle,
    /// Hovered or selected state.
    Hover,
    /// Pressed or active state.
    Active,
}

/// Button visual style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    dead_code,
    reason = "Shared palette for in-match panels and upcoming menu screens"
)]
pub(crate) enum ButtonStyle {
    /// Standard blue-bordered screen button.
    Blue,
    /// Red-bordered warning/exit button.
    Red,
    /// Scoreboard row highlight (`frame 1..3`).
    ScoreRow,
    /// Dark option toggle button.
    OptionDark,
    /// Blue-tinted option toggle button.
    OptionBlue,
}

/// Panel background style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    dead_code,
    reason = "Shared panel styles for in-match panels and upcoming menu screens"
)]
pub(crate) enum PanelStyle {
    /// Translucent navy window (`#0E2236e5`).
    Window,
    /// Translucent dark box (`#000000d9`).
    Dark,
    /// Translucent dark box with 1px black border (`#000000b3` / `#000000`).
    Bordered,
    /// Horizontal fade gradient (`#000000b3` to `#00000000`).
    ChatGradient,
}

/// Solid-filled rectangle clip at `(x, y)` of size `(w, h)`.
pub(crate) fn solid_rect(rectangle: (f64, f64, f64, f64), fill: [u8; 4]) -> Clip {
    Clip {
        graphics: Some(vec![Operation::Shape(ShapeRectangle {
            rectangle,
            fill,
            stroke: None,
        })]),
        ..Clip::default()
    }
}

/// Panel clip at `(horizontal, vertical)` of size `(width, height)` with `children`.
pub(crate) fn panel_clip(
    (horizontal, vertical): (f64, f64),
    (width, height): (f64, f64),
    style: PanelStyle,
    children: Vec<Clip>,
) -> Clip {
    let operation = match style {
        PanelStyle::Window => Operation::Shape(ShapeRectangle {
            rectangle: (0.0, 0.0, width, height),
            fill: PANEL_WINDOW_FILL,
            stroke: None,
        }),
        PanelStyle::Dark => Operation::Shape(ShapeRectangle {
            rectangle: (0.0, 0.0, width, height),
            fill: PANEL_DARK_FILL,
            stroke: None,
        }),
        PanelStyle::Bordered => Operation::Shape(ShapeRectangle {
            rectangle: (0.0, 0.0, width, height),
            fill: PANEL_BORDERED_FILL,
            stroke: Some((STROKE_WIDTH, PANEL_BORDER_STROKE)),
        }),
        PanelStyle::ChatGradient => Operation::Gradient(ShapeGradient {
            rectangle: (0.0, 0.0, width, height),
            start: (0.0, 0.0),
            end: (width, 0.0),
            colors: [PANEL_BORDERED_FILL, PANEL_TRANSPARENT],
        }),
    };
    Clip {
        horizontal,
        vertical,
        graphics: Some(vec![operation]),
        children,
        ..Clip::default()
    }
}

/// Pick one entry from a 3-state `[idle, hover, active]` array.
const fn pick_state<Item: Copy>(entries: [Item; 3], state: ButtonState) -> Item {
    let [idle, hover, active] = entries;
    match state {
        ButtonState::Idle => idle,
        ButtonState::Hover => hover,
        ButtonState::Active => active,
    }
}

/// Button background box at `(horizontal, vertical)` of size `(width, height)`.
pub(crate) fn button_box_clip(
    (horizontal, vertical): (f64, f64),
    (width, height): (f64, f64),
    style: ButtonStyle,
    state: ButtonState,
    children: Vec<Clip>,
) -> Clip {
    let (fill, stroke) = match style {
        ButtonStyle::Blue => (
            pick_state(BLUE_FILLS, state),
            Some((STROKE_WIDTH, pick_state(BLUE_STROKES, state))),
        ),
        ButtonStyle::Red => (
            pick_state(RED_FILLS, state),
            Some((STROKE_WIDTH, pick_state(RED_STROKES, state))),
        ),
        ButtonStyle::ScoreRow => (pick_state(SCORE_ROW_FILLS, state), None),
        ButtonStyle::OptionDark => (pick_state(OPTION_DARK_FILLS, state), None),
        ButtonStyle::OptionBlue => (pick_state(OPTION_BLUE_FILLS, state), None),
    };
    Clip {
        horizontal,
        vertical,
        graphics: Some(vec![Operation::Shape(ShapeRectangle {
            rectangle: (0.0, 0.0, width, height),
            fill,
            stroke,
        })]),
        children,
        ..Clip::default()
    }
}

/// Standard captioned blue/red button clip.
pub(crate) fn captioned_button_clip(
    place: (f64, f64),
    (width, height): (f64, f64),
    style: ButtonStyle,
    state: ButtonState,
    text_key: &UiText,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Clip {
    let text_x = (width / HALF * TEXT_QUALITY_SCALE).round() / TEXT_QUALITY_SCALE;
    let text_y =
        ((height / HALF + BUTTON_CAPTION_OFFSET) * TEXT_QUALITY_SCALE).round() / TEXT_QUALITY_SCALE;
    let label = text_clip((text_x, text_y), 1.0, text_key, texts);
    button_box_clip(place, (width, height), style, state, vec![label])
}

/// Baseline vertical coordinate of a `create_label`-style text field:
/// `vertical + Math.round(size / 2 * 0.8)`.
pub(crate) fn label_baseline(vertical: f64, size: f64) -> f64 {
    let (divisor, factor) = BASELINE_FACTOR;
    vertical + (size / divisor * factor).round()
}

/// Precached text field clip at `(horizontal, vertical)` scaled by `1/3`.
pub(crate) fn text_clip(
    (horizontal, vertical): (f64, f64),
    alpha: f64,
    key: &UiText,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Clip {
    Clip {
        horizontal,
        vertical,
        scale_x: TEXT_SCALE,
        scale_y: TEXT_SCALE,
        alpha,
        graphics: Some(
            texts
                .get(key)
                .map(|image| Operation::Image(*image))
                .into_iter()
                .collect(),
        ),
        ..Clip::default()
    }
}

/// Clipped scroll container and optional right-hand scrollbar thumb.
pub(crate) fn scroll_container_clips(
    (horizontal, vertical): (f64, f64),
    (width, height): (f64, f64),
    scroll_y: f64,
    content_height: f64,
    children: Vec<Clip>,
) -> Vec<Clip> {
    let inner = Clip {
        vertical: scroll_y,
        children,
        ..Clip::default()
    };
    let clipped = Clip {
        horizontal,
        vertical,
        mask_rect: Some((-SCROLL_CLIP_OUTSET, 0.0, width + SCROLL_CLIP_OUTSET, height)),
        children: vec![inner],
        ..Clip::default()
    };
    let mut clips = vec![clipped];
    let max_scroll = (content_height - height).max(0.0);
    if max_scroll > 0.0 && content_height > 0.0 {
        let thumb_height = (height * (height / content_height)).max(SCROLLBAR_WIDTH);
        let ratio = (-scroll_y / max_scroll).clamp(0.0, 1.0);
        let thumb_y = vertical + ratio * (height - thumb_height);
        clips.push(button_box_clip(
            (horizontal + width, thumb_y),
            (SCROLLBAR_WIDTH, thumb_height),
            ButtonStyle::Blue,
            ButtonState::Idle,
            Vec::new(),
        ));
    }
    clips
}

/// Standard screen title bar (`(18, 19, 549, 21)` with blue fade gradient).
pub(crate) fn title_bar_clip(caption: &str, texts: &BTreeMap<UiText, DrawImage>) -> Clip {
    let (left, top, width, height) = TITLE_BAR_RECT;
    let ((text_x, text_y), size, spacing) = TITLE_BAR_TEXT;
    let key = UiText::plain(caption, UiFont::EuropeExt, size, Align::Left, COLOR_TITLE)
        .with_letter_spacing(spacing);
    let label = text_clip((text_x, label_baseline(text_y, size)), 1.0, &key, texts);
    Clip {
        horizontal: left,
        vertical: top,
        graphics: Some(vec![Operation::Gradient(ShapeGradient {
            rectangle: (0.0, 0.0, width, height),
            start: (0.0, 0.0),
            end: (width, 0.0),
            colors: TITLE_BAR_GRADIENT,
        })]),
        children: vec![label],
        ..Clip::default()
    }
}
