use crate::desktop::game::display::color::{ColorTransform, channel, svg_number};
use pb2_game::level_variables::VariableValue;
use tiny_skia::{ColorU8, Pixmap};

/// The input values the expected channels are given for.
const VALUES: [u8; 8] = [0, 1, 5, 13, 77, 128, 200, 255];

/// The channels the pinned Chrome gives for [`VALUES`] of an opaque
/// pixel, red, green and blue, for each multiplier set
/// (`tools/oracle/color-filter.ts`, target/color-filter.json).
const MEASURED: [([f32; 3], [[u8; 8]; 3]); 5] = [
    (
        [0.5, 0.5, 0.5],
        [
            [0, 0, 2, 7, 38, 64, 100, 128],
            [0, 0, 2, 7, 38, 64, 100, 128],
            [0, 0, 2, 7, 38, 64, 100, 128],
        ],
    ),
    (
        [0.3, 1.7, 0.85],
        [
            [0, 0, 2, 4, 23, 38, 60, 76],
            [0, 2, 8, 22, 131, 218, 255, 255],
            [0, 1, 4, 11, 65, 109, 170, 217],
        ],
    ),
    (
        [0.1, 0.2, 0.05],
        [
            [0, 0, 0, 1, 8, 13, 20, 26],
            [0, 0, 1, 3, 15, 26, 40, 51],
            [0, 0, 0, 1, 4, 6, 10, 13],
        ],
    ),
    (
        [2.0, 3.0, 1.25],
        [
            [0, 2, 10, 26, 154, 255, 255, 255],
            [0, 3, 15, 39, 231, 255, 255, 255],
            [0, 1, 6, 16, 96, 160, 250, 255],
        ],
    ),
    (
        [-1.0, 0.0, 0.5],
        [
            [0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 2, 7, 38, 64, 100, 128],
        ],
    ),
];

/// Each channel agrees with the pinned Chrome's filter, ties rounded to
/// even (`0.5*1` gives 0, `0.5*5` gives 2) and the results clamped.
#[test]
fn channels_agree_with_the_measured_filter() {
    for (multipliers, expected) in MEASURED {
        for (multiplier, wanted) in multipliers.iter().zip(expected) {
            let produced = VALUES.map(|value| channel(value, *multiplier));
            assert_eq!(produced, wanted, "multiplier {multiplier}");
        }
    }
}

/// A one pixel image of `color`, opaque.
fn pixel_image(color: ColorU8) -> Result<Pixmap, String> {
    let mut image = Pixmap::new(1, 1).ok_or("no pixmap")?;
    *image.pixels_mut().first_mut().ok_or("no pixel")? = color.premultiply();
    Ok(image)
}

/// The color of a one pixel image.
fn pixel_of(image: &Pixmap) -> Result<ColorU8, String> {
    Ok(image.pixels().first().ok_or("no pixel")?.demultiply())
}

/// An opaque pixel through a transform, as the sky is.
#[test]
fn an_opaque_image_is_tinted() -> Result<(), String> {
    let image = pixel_image(ColorU8::from_rgba(77, 200, 128, 255))?;
    let tinted = ColorTransform::of_numbers([0.3, 1.7, 0.85]).apply(&image);
    assert_eq!(pixel_of(&tinted)?, ColorU8::from_rgba(23, 255, 109, 255));
    Ok(())
}

/// Multipliers the filter's `values` cannot read leave the image as it
/// is, as in the pinned Chrome: a text that is no number, `undefined`
/// (which `join` writes as nothing) and NaN.
#[test]
fn unreadable_multipliers_are_the_identity() -> Result<(), String> {
    let image = pixel_image(ColorU8::from_rgba(77, 200, 128, 255))?;
    for transform in [
        ColorTransform::of_variables(&[
            VariableValue::Text("0.5".to_owned()),
            VariableValue::Text("abc".to_owned()),
            VariableValue::Number(1.0),
        ]),
        ColorTransform::of_variables(&[
            VariableValue::Undefined,
            VariableValue::Number(1.0),
            VariableValue::Number(1.0),
        ]),
        ColorTransform::of_numbers([f64::NAN, 1.0, 1.0]),
    ] {
        assert_eq!(transform.apply(&image).pixels(), image.pixels());
    }
    let readable = ColorTransform::of_variables(&[
        VariableValue::Text("0.5".to_owned()),
        VariableValue::Number(0.5),
        VariableValue::Text(".5e0".to_owned()),
    ]);
    assert_eq!(readable, ColorTransform::of_numbers([0.5, 0.5, 0.5]));
    Ok(())
}

/// The SVG number grammar of a `values` list, as the pinned Chrome reads
/// it (`tools/oracle/color-filter.ts`: `.5e0`, `+.5` and `5E-1` read as
/// 0.5; `1.`, `1e` and `Infinity` make the identity).
#[test]
fn svg_numbers_are_read_by_their_grammar() {
    assert_eq!(svg_number("1"), Some(1.0));
    assert_eq!(svg_number("-2.5"), Some(-2.5));
    assert_eq!(svg_number("+.5"), Some(0.5));
    assert_eq!(svg_number("3e2"), Some(300.0));
    assert_eq!(svg_number("1.5E-1"), Some(0.15));
    assert_eq!(svg_number("abc"), None);
    assert_eq!(svg_number("NaN"), None);
    assert_eq!(svg_number("Infinity"), None);
    assert_eq!(svg_number(""), None);
    assert_eq!(svg_number("1."), None);
    assert_eq!(svg_number("1e"), None);
}
