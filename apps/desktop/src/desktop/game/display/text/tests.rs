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
    let width = |font: &mut Font, text: &str| font.measure(text, (30.0, 0.0)).width;
    assert!((width(&mut font, "O") - 27.0).abs() < f32::EPSILON);
    assert!((width(&mut font, "Observer") - 174.0).abs() < f32::EPSILON);
    eprintln!(
        "AV {} {:?}",
        width(&mut font, "AV"),
        font.shape("AV", (30.0, 0.0))
    );
    assert!((width(&mut font, "AV") - 47.0).abs() < f32::EPSILON);
    assert_eq!(font.shape("A V", (30.0, 0.0)).words.len(), 3);
    Ok(())
}

/// `measureText` of "Observer": its ink from 1 to 173, 21 above the
/// baseline (the hinted top of `O`), none below.
#[test]
fn the_ink_box_is_the_glyphs_rectangles() -> Result<(), String> {
    let mut font = label_font()?;
    let measured = font.measure("Observer", (30.0, 0.0));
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
        color: [255, 255, 255, 255],
        shadows: &[],
        letter_spacing: 0.0,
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
        color: [255, 255, 255, 255],
        shadows: &[],
        letter_spacing: 0.0,
    };
    let (left_canvas, left_place) = precache(&mut font, &field(Align::Left)).ok_or("left")?;
    let (right_canvas, right_place) = precache(&mut font, &field(Align::Right)).ok_or("right")?;
    let measured = font.measure("Ok", (30.0, 0.0));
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
const COLORS: [[u8; 4]; 5] = [
    [0xAA, 0xFF, 0xAA, 0xFF],
    [0xFF, 0xFF, 0x22, 0xFF],
    [0xFF, 0x88, 0x88, 0xFF],
    [0xFF, 0xFF, 0xFF, 0xFF],
    [0xAA, 0xFF, 0xAA, 0xFF],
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
/// text fields, plain and shadowed, through the PNG round trip
/// ([`round_trip`]), and the browser's: none.
const TEXT_TOLERANCE: u8 = 0;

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
/// [`TEXT_TOLERANCE`]. Ignored: it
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
        let measured = font.measure(text, (30.0, 0.0));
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
                letter_spacing: 0.0,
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
                    if largest > TEXT_TOLERANCE {
                        failures.push(format!("{kind} {index}: {largest}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}

/// A font of `assets/fonts` by its file name.
fn asset_font(file: &str) -> Result<Font, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/fonts")
        .join(file);
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    Font::from_bytes(bytes).ok_or_else(|| format!("{file} does not parse"))
}

/// The color of a CSS `#RRGGBBAA` text.
fn color_with_alpha(text: &str) -> Option<[u8; 4]> {
    let digits = text.strip_prefix('#')?;
    let channel = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?, channel(6)?])
}

/// One field of `cases.json`.
#[derive(Debug)]
struct Case {
    /// The font file.
    file: String,
    /// The size in pixels.
    size: f64,
    /// The text.
    text: String,
    /// The fill color.
    color: [u8; 4],
    /// The drop shadows.
    shadows: Vec<Shadow>,
    /// The browser's `measureText`, centered.
    metrics: Vec<f64>,
    /// `letterSpacing` in pixels.
    letter_spacing: f64,
}

/// The fields of `cases.json`.
fn read_cases(folder: &Path) -> Result<Vec<Case>, String> {
    let text =
        std::fs::read_to_string(folder.join("cases.json")).map_err(|error| error.to_string())?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let mut cases = Vec::new();
    for entry in value.as_array().ok_or("not a list")? {
        let field = |name: &str| entry.get(name).ok_or(format!("no {name}"));
        let mut shadows = Vec::new();
        for shadow in field("shadows")?.as_array().ok_or("shadows")? {
            let number = |at: usize| shadow.get(at).and_then(serde_json::Value::as_f64);
            shadows.push(Shadow {
                offset: (number(0).ok_or("x")?, number(1).ok_or("y")?),
                blur: number(2).ok_or("blur")?,
                color: shadow
                    .get(3)
                    .and_then(serde_json::Value::as_str)
                    .and_then(color_with_alpha)
                    .ok_or("color")?,
            });
        }
        cases.push(Case {
            file: field("file")?.as_str().ok_or("file")?.to_owned(),
            size: field("size")?.as_f64().ok_or("size")?,
            text: field("text")?.as_str().ok_or("text")?.to_owned(),
            color: crate::desktop::game::display::text::field::fill_color(
                field("color")?.as_str().ok_or("color")?,
            ),
            shadows,
            metrics: field("metrics")?
                .as_array()
                .ok_or("metrics")?
                .iter()
                .filter_map(serde_json::Value::as_f64)
                .collect(),
            letter_spacing: entry
                .get("letterSpacing")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0),
        });
    }
    Ok(cases)
}

/// The fields of `cases.json` (the small blurs, the TrueType fonts, the
/// decorations' and the HUD's sizes, default ignorables, right to left
/// text, and Hebrew, which every font of the page lacks, drawn from the
/// fallback font) measure as the browser's
/// `measureText` and their precached canvases equal the browser's
/// (`case-<index>.png`) within [`TEXT_TOLERANCE`]. Ignored: it needs the
/// browser's drawings.
#[test]
#[ignore = "needs the browser's drawings under target/"]
fn the_cases_match_the_browsers() -> Result<(), String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens/text");
    let mut fonts = std::collections::BTreeMap::new();
    let mut failures = Vec::new();
    for (index, case) in read_cases(&folder)?.iter().enumerate() {
        if !fonts.contains_key(&case.file) {
            fonts.insert(case.file.clone(), asset_font(&case.file)?);
        }
        let font = fonts.get_mut(&case.file).ok_or("no font")?;
        let size = num_traits::ToPrimitive::to_f32(&case.size).ok_or("size")?;
        let spacing = num_traits::ToPrimitive::to_f32(&case.letter_spacing).ok_or("spacing")?;
        let measured = font.measure(&case.text, (size, spacing));
        let width = f64::from(measured.width);
        let (left, top, right, bottom) = measured.ink.unwrap_or_default();
        let app = vec![
            width,
            -f64::from(left) + width / 2.0,
            f64::from(right) - width / 2.0,
            -f64::from(top),
            f64::from(bottom),
        ];
        if app != case.metrics {
            eprintln!(
                "{index} {}: app {app:?}, browser {:?}",
                case.text, case.metrics
            );
            failures.push(format!("{index}: metrics"));
        }
        let field = Field {
            text: &case.text,
            is_truthy: true,
            size: case.size,
            align: Align::Center,
            color: case.color,
            shadows: &case.shadows,
            letter_spacing: case.letter_spacing,
        };
        let (canvas, _) = precache(font, &field).ok_or("no canvas")?;
        let _ = canvas.save_png(folder.join(format!("app-case-{index}.png")));
        let browser = tiny_skia::Pixmap::load_png(folder.join(format!("case-{index}.png")))
            .map_err(|error| error.to_string())?;
        let written = round_trip(&canvas).ok_or("no round trip")?;
        match compare(&written, &browser) {
            None => {
                eprintln!(
                    "{index}: app {}x{}, browser {}x{}",
                    canvas.width(),
                    canvas.height(),
                    browser.width(),
                    browser.height()
                );
                failures.push(format!("{index}: size"));
            }
            Some((largest, above)) => {
                eprintln!(
                    "{index} {} {}: largest {largest}, above 1, 4, 16: {above:?}",
                    case.file, case.text
                );
                if largest > TEXT_TOLERANCE {
                    failures.push(format!("{index}: {largest}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}

/// The lookups `features` name in `script`'s default language system of
/// `font`, with the lookups their chained context rules call.
fn reachable_lookups(
    font: &skrifa::FontRef<'_>,
    script: skrifa::Tag,
    features: &[skrifa::Tag],
) -> Result<Vec<u16>, String> {
    use skrifa::raw::TableProvider;
    use skrifa::raw::tables::gsub::SubstitutionSubtables;
    use skrifa::raw::tables::layout::ChainedSequenceContext;
    let Ok(gsub) = font.gsub() else {
        return Ok(Vec::new());
    };
    let scripts = gsub.script_list().map_err(|error| error.to_string())?;
    let list = gsub.feature_list().map_err(|error| error.to_string())?;
    let lookups = gsub.lookup_list().map_err(|error| error.to_string())?;
    let Some(record) = scripts
        .script_records()
        .iter()
        .find(|record| record.script_tag() == script)
    else {
        return Ok(Vec::new());
    };
    let found = record
        .script(scripts.offset_data())
        .map_err(|error| error.to_string())?;
    let Some(Ok(language)) = found.default_lang_sys() else {
        return Ok(Vec::new());
    };
    let mut reached: Vec<u16> = Vec::new();
    for index in language.feature_indices() {
        let feature_record = list
            .feature_records()
            .get(usize::from(index.get()))
            .ok_or("feature")?;
        if !features.contains(&feature_record.feature_tag()) {
            continue;
        }
        let feature = feature_record
            .feature(list.offset_data())
            .map_err(|error| error.to_string())?;
        reached.extend(
            feature
                .lookup_list_indices()
                .iter()
                .map(skrifa::raw::types::BigEndian::get),
        );
    }
    let mut at = 0;
    while let Some(index) = reached.get(at).copied() {
        at += 1;
        let lookup = lookups
            .lookups()
            .get(usize::from(index))
            .map_err(|error| error.to_string())?;
        let Ok(SubstitutionSubtables::ChainContextual(subtables)) = lookup.subtables() else {
            continue;
        };
        for subtable in subtables.iter().filter_map(Result::ok) {
            let mut records = Vec::new();
            match subtable {
                ChainedSequenceContext::Format1(format) => {
                    for set in format.chained_seq_rule_sets().iter().flatten().flatten() {
                        for rule in set.chained_seq_rules().iter().flatten() {
                            records.extend_from_slice(rule.seq_lookup_records());
                        }
                    }
                }
                ChainedSequenceContext::Format2(format) => {
                    for set in format
                        .chained_class_seq_rule_sets()
                        .iter()
                        .flatten()
                        .flatten()
                    {
                        for rule in set.chained_class_seq_rules().iter().flatten() {
                            records.extend_from_slice(rule.seq_lookup_records());
                        }
                    }
                }
                ChainedSequenceContext::Format3(format) => {
                    records.extend_from_slice(format.seq_lookup_records());
                }
            }
            for nested in records {
                if !reached.contains(&nested.lookup_list_index()) {
                    reached.push(nested.lookup_list_index());
                }
            }
        }
    }
    Ok(reached)
}

/// Every substitution lookup the shaping's features reach in the page's
/// three fonts, in the scripts `HarfBuzz` picks for Latin, Cyrillic and
/// Greek text, has the lookup flags 0 (no glyph is skipped) and none is a
/// reverse chained lookup; `EuropeExt` has no substitution table.
#[test]
fn the_fonts_lookups_skip_no_glyph() -> Result<(), String> {
    use skrifa::raw::TableProvider;
    let features = [
        "rvrn", "ltra", "ltrm", "ccmp", "locl", "rlig", "calt", "clig", "liga", "rclt",
    ]
    .map(|tag| skrifa::Tag::new_checked(tag.as_bytes()).unwrap_or_default());
    let scripts = ["latn", "DFLT", "dflt", "cyrl", "grek"]
        .map(|tag| skrifa::Tag::new_checked(tag.as_bytes()).unwrap_or_default());
    let mut reached_any = 0;
    for file in ["EuropeExtNonBold.otf", "Roboto.ttf", "DejaVuSansMono.ttf"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/fonts")
            .join(file);
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let font = skrifa::FontRef::new(&bytes).map_err(|error| error.to_string())?;
        if file == "EuropeExtNonBold.otf" {
            assert!(font.gsub().is_err(), "EuropeExt has a substitution table");
        }
        for script in scripts {
            for index in reachable_lookups(&font, script, &features)? {
                let lookup = font
                    .gsub()
                    .and_then(|gsub| gsub.lookup_list())
                    .and_then(|list| list.lookups().get(usize::from(index)))
                    .map_err(|error| error.to_string())?;
                assert_eq!(lookup.lookup_flag().to_bits(), 0, "{file} lookup {index}");
                assert_ne!(lookup.lookup_type(), 8, "{file} lookup {index}");
                reached_any += 1;
            }
        }
    }
    assert!(reached_any > 0);
    Ok(())
}

/// The largest deviation of a filter the page makes, a drop shadow's 8
/// (`tools/oracle/filter-blurs.test.ts` reads every one from the game).
const LARGEST_PAGE_BLUR: f32 = 8.0;

/// The box blur's window reaches the one Skia rescales the image from
/// (255) only above a deviation of 135.37, and the page's largest blur
/// stays far below it, so the unported rescaling never applies.
#[test]
fn the_largest_blur_is_below_the_rescale() {
    use crate::desktop::game::display::text::shadow::{MAXIMUM_WINDOW, box_window};
    assert_eq!(box_window(135.37), MAXIMUM_WINDOW - 1);
    assert_eq!(box_window(135.38), MAXIMUM_WINDOW);
    assert!(box_window(LARGEST_PAGE_BLUR) < MAXIMUM_WINDOW);
}
