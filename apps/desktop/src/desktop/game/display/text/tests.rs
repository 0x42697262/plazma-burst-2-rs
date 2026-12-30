//! The shaping, measuring and drawing of the labels' web font against
//! the pinned browser's (`tools/oracle/text-draw.ts`).
use crate::desktop::game::display::text::Font;
use crate::desktop::game::display::text::field::{Align, Field, Shadow, precache};
use std::path::Path;

/// The labels' font from `assets/fonts`.
fn label_font() -> Result<Font, String> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/EuropeExtNonBold.otf");
    let bytes = std::fs::read(file).map_err(|error| error.to_string())?;
    Font::from_bytes(bytes).ok_or_else(|| String::from("the font does not parse"))
}

/// A glyph's advance is the font's at 30 pixels rounded (`O` 27.36 is
/// 27); the pair `A V` is kerned by -100 units, -3 pixels; a space is a
/// word of its own.
#[test]
fn the_advances_round_and_pairs_kern() -> Result<(), String> {
    let mut font = label_font()?;
    let width = |font: &mut Font, text: &str| font.measure(text, 30.0).width;
    assert!((width(&mut font, "O") - 27.0).abs() < f32::EPSILON);
    assert!((width(&mut font, "Observer") - 174.0).abs() < f32::EPSILON);
    eprintln!("AV {} {:?}", width(&mut font, "AV"), font.shape("AV", 30.0));
    assert!((width(&mut font, "AV") - 47.0).abs() < f32::EPSILON);
    assert_eq!(font.shape("A V", 30.0).words.len(), 3);
    Ok(())
}

/// `measureText` of "Observer": its ink from 1 to 173, 21 above the
/// baseline (the hinted top of `O`), none below.
#[test]
fn the_ink_box_is_the_glyphs_rectangles() -> Result<(), String> {
    let mut font = label_font()?;
    let measured = font.measure("Observer", 30.0);
    assert_eq!(measured.ink, Some((1.0, -21.0, 173.0, 0.0)));
    Ok(())
}

/// A field of a text that is not truthy sets no filter; one of no ink
/// draws nothing.
#[test]
fn an_empty_field_draws_nothing() -> Result<(), String> {
    let mut font = label_font()?;
    let field = Field {
        text: "",
        is_truthy: false,
        size: 30.0,
        align: Align::Left,
        color: [255, 255, 255],
        shadows: &[],
    };
    assert!(precache(&mut font, &field).is_none());
    Ok(())
}

/// A field aligned left keeps the origin in its bounds (`x1` is 0, the
/// ink starting right of it); aligned right, its canvas lies left of the
/// origin, its left side the text's width further left, less the
/// ink's start.
#[test]
fn the_alignment_moves_the_canvas() -> Result<(), String> {
    let mut font = label_font()?;
    let field = |align: Align| Field {
        text: "Ok",
        is_truthy: true,
        size: 30.0,
        align,
        color: [255, 255, 255],
        shadows: &[],
    };
    let (left_canvas, left_place) = precache(&mut font, &field(Align::Left)).ok_or("left")?;
    let (right_canvas, right_place) = precache(&mut font, &field(Align::Right)).ok_or("right")?;
    let measured = font.measure("Ok", 30.0);
    let (width, ink_left) = (
        f64::from(measured.width),
        f64::from(measured.ink.ok_or("no ink")?.0),
    );
    assert!((left_place.0 - right_place.0 - (width - ink_left)).abs() < f64::EPSILON);
    assert_eq!(left_canvas.height(), right_canvas.height());
    Ok(())
}

/// The texts of `tools/oracle/text-draw.ts`.
const TEXTS: [&str; 5] = ["Observer", "Proxy", "AV To Te", "Wyvern Lily", "Ok"];

/// Their colors.
const COLORS: [[u8; 3]; 5] = [
    [0xAA, 0xFF, 0xAA],
    [0xFF, 0xFF, 0x22],
    [0xFF, 0x88, 0x88],
    [0xFF, 0xFF, 0xFF],
    [0xAA, 0xFF, 0xAA],
];

/// The label's shadows.
const SHADOWS: [Shadow; 2] = [
    Shadow {
        offset: (0.0, 0.0),
        blur: 3.0,
        color: [0, 0, 0, 0x7F],
    },
    Shadow {
        offset: (1.5, 1.5),
        blur: 0.0,
        color: [0, 0, 0, 0xFF],
    },
];

/// The label's first shadow alone, with a transparent second one that
/// widens the canvas as the pair does and leaves the picture as it is.
const BLUR_ONLY: [Shadow; 2] = [
    SHADOWS[0],
    Shadow {
        color: [0, 0, 0, 0],
        ..SHADOWS[1]
    },
];

/// The label's second shadow alone, after a transparent first one.
const OFFSET_ONLY: [Shadow; 2] = [
    Shadow {
        color: [0, 0, 0, 0],
        ..SHADOWS[0]
    },
    SHADOWS[1],
];

/// The largest difference of a premultiplied channel between the app's
/// text fields without filters, through the PNG round trip
/// ([`round_trip`]), and the browser's: measured 0 but for one value of
/// 1 ("Wyvern Lily").
const TEXT_TOLERANCE: u8 = 1;

/// The same through the label's shadows: measured 2 to 3, the app's
/// shadow pixels 2 above the browser's in places.
///
/// # UNVERIFIED
/// Which step of the filter (the blur's bounds, the color's quantizing,
/// the moved shadow's sampling at the layer's edges) gives the 2 is not
/// found yet.
const SHADOW_TOLERANCE: u8 = 3;

/// `canvas` as the browser's `toDataURL` writes it and the test reads it
/// back: each pixel divided by its alpha in the float pipeline
/// (`unpremul`, stored rounded to the nearest even), then premultiplied
/// again as `load_png` does.
fn round_trip(canvas: &tiny_skia::Pixmap) -> Option<tiny_skia::Pixmap> {
    let mut written = canvas.clone();
    for pixel in written.pixels_mut() {
        let alpha = f32::from(pixel.alpha()) * (1.0 / 255.0);
        let scale = if alpha == 0.0 {
            0.0
        } else {
            1.0 / alpha
        };
        let channel = |value: u8| {
            let unpremultiplied = (f32::from(value) * (1.0 / 255.0) * scale * 255.0)
                .clamp(0.0, 255.0)
                .round_ties_even();
            num_traits::ToPrimitive::to_u8(&unpremultiplied)
        };
        let straight = tiny_skia::ColorU8::from_rgba(
            channel(pixel.red())?,
            channel(pixel.green())?,
            channel(pixel.blue())?,
            pixel.alpha(),
        );
        *pixel = straight.premultiply();
    }
    Some(written)
}

/// Each channel's largest difference of two pictures of one size and how
/// many differ by more than 1, 4 and 16; `None` for two sizes.
fn compare(app: &tiny_skia::Pixmap, browser: &tiny_skia::Pixmap) -> Option<(u8, [u64; 3])> {
    if (app.width(), app.height()) != (browser.width(), browser.height()) {
        return None;
    }
    let mut largest = 0_u8;
    let mut above = [0_u64; 3];
    for (one, other) in app.pixels().iter().zip(browser.pixels()) {
        for difference in [
            one.red().abs_diff(other.red()),
            one.green().abs_diff(other.green()),
            one.blue().abs_diff(other.blue()),
            one.alpha().abs_diff(other.alpha()),
        ] {
            largest = largest.max(difference);
            for (limit, counted) in [1_u8, 4, 16].iter().zip(above.iter_mut()) {
                if difference > *limit {
                    *counted += 1;
                }
            }
        }
    }
    Some((largest, above))
}

/// The labels' widths and ink boxes equal the pinned browser's
/// `measureText`, and their precached canvases, plain and with the
/// label's shadows (both, and each alone), equal the browser's
/// (`target/screens/text`, `tools/oracle/text-draw.ts`) within
/// [`TEXT_TOLERANCE`] and [`SHADOW_TOLERANCE`]. Ignored: it
/// needs the browser's drawings.
#[test]
#[ignore = "needs the browser's drawings under target/"]
#[expect(clippy::float_cmp, reason = "The measures are compared exactly")]
fn the_text_fields_match_the_browsers() -> Result<(), String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens/text");
    let metrics: Vec<[f64; 5]> = serde_json::from_str(
        &std::fs::read_to_string(folder.join("metrics.json")).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let mut font = label_font()?;
    let mut failures = Vec::new();
    for (index, (text, color)) in TEXTS.iter().zip(COLORS).enumerate() {
        let measured = font.measure(text, 30.0);
        let width = f64::from(measured.width);
        let (left, top, right, bottom) = measured.ink.unwrap_or_default();
        let app = [
            width,
            -f64::from(left) + width / 2.0,
            f64::from(right) - width / 2.0,
            -f64::from(top),
            f64::from(bottom),
        ];
        let browser = metrics.get(index).ok_or("no metrics")?;
        eprintln!("{text}: app {app:?}, browser {browser:?}");
        if app != *browser {
            failures.push(format!("{text}: metrics"));
        }
        for (kind, shadows) in [
            ("plain", &[][..]),
            ("label", &SHADOWS[..]),
            ("blur", &BLUR_ONLY[..]),
            ("offset", &OFFSET_ONLY[..]),
        ] {
            let field = Field {
                text,
                is_truthy: true,
                size: 30.0,
                align: Align::Center,
                color,
                shadows,
            };
            let (canvas, _) = precache(&mut font, &field).ok_or("no canvas")?;
            let _ = canvas.save_png(folder.join(format!("app-{kind}-{index}.png")));
            let browser = tiny_skia::Pixmap::load_png(folder.join(format!("{kind}-{index}.png")))
                .map_err(|error| error.to_string())?;
            let written = round_trip(&canvas).ok_or("no round trip")?;
            match compare(&written, &browser) {
                None => {
                    eprintln!(
                        "{kind} {index}: app {}x{}, browser {}x{}",
                        canvas.width(),
                        canvas.height(),
                        browser.width(),
                        browser.height()
                    );
                    failures.push(format!("{kind} {index}: size"));
                }
                Some((largest, above)) => {
                    eprintln!("{kind} {index}: largest {largest}, above 1, 4, 16: {above:?}");
                    let tolerance = if shadows.is_empty() {
                        TEXT_TOLERANCE
                    } else {
                        SHADOW_TOLERANCE
                    };
                    if largest > tolerance {
                        failures.push(format!("{kind} {index}: {largest}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}
