use crate::desktop::game::display::color::{ColorTransform, svg_number};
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

/// One opaque gray value through a transform of `multiplier` in every
/// channel.
fn channel(value: u8, multiplier: f64) -> u8 {
    let Some(mut image) = Pixmap::new(1, 1) else {
        return 0;
    };
    image.fill(tiny_skia::Color::from_rgba8(value, value, value, 255));
    let tinted = ColorTransform::of_numbers([multiplier; 3]).apply(&image);
    tinted
        .pixel(0, 0)
        .map(tiny_skia::PremultipliedColorU8::red)
        .unwrap_or_default()
}

/// Each channel agrees with the pinned Chrome's filter, ties rounded to
/// even (`0.5*1` gives 0, `0.5*5` gives 2) and the results clamped.
#[test]
fn channels_agree_with_the_measured_filter() {
    for (multipliers, expected) in MEASURED {
        for (multiplier, wanted) in multipliers.iter().zip(expected) {
            let produced = VALUES.map(|value| channel(value, f64::from(*multiplier)));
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
    assert_eq!(
        readable.apply(&image).pixels(),
        ColorTransform::of_numbers([0.5, 0.5, 0.5])
            .apply(&image)
            .pixels()
    );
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

/// The largest difference of a premultiplied channel between the app's
/// color matrix and the browser's: the browser's pixels are read back
/// divided by their alpha and multiplied again here.
const MATRIX_TOLERANCE: u8 = 1;

/// The color matrices of `tools/oracle/color-matrix.ts` give the pinned
/// browser's pixels (`target/screens/color-matrix.json`), each channel
/// of every pixel. Ignored: it needs the browser's pixels.
#[test]
#[ignore = "needs the browser's pixels under target/"]
fn the_color_matrices_match_the_browsers() -> Result<(), String> {
    use crate::desktop::game::display::color::ColorMatrix;
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/screens/color-matrix.json");
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    let read: serde_json::Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let bytes = |value: &serde_json::Value| -> Vec<u8> {
        value
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_u64().and_then(|found| u8::try_from(found).ok()))
                    .collect()
            })
            .unwrap_or_default()
    };
    let source = bytes(read.get("source").ok_or("no source")?);
    let mut image = tiny_skia::Pixmap::new(256, 3).ok_or("no image")?;
    for (pixel, channels) in image.pixels_mut().iter_mut().zip(source.chunks(4)) {
        if let [red, green, blue, alpha] = channels {
            *pixel = tiny_skia::ColorU8::from_rgba(*red, *green, *blue, *alpha).premultiply();
        }
    }
    for drawn in read
        .get("drawn")
        .and_then(serde_json::Value::as_array)
        .ok_or("no drawings")?
    {
        let values = drawn
            .get("values")
            .and_then(serde_json::Value::as_str)
            .ok_or("no values")?;
        let expected = bytes(drawn.get("pixels").ok_or("no pixels")?);
        let filtered = ColorMatrix::of_values_text(values).apply(&image);
        let mut largest = [0_u8; 3];
        let mut differing = [0_usize; 3];
        for (index, (pixel, channels)) in
            filtered.pixels().iter().zip(expected.chunks(4)).enumerate()
        {
            let row = index / 256;
            let browser = tiny_skia::ColorU8::from_rgba(
                channels.first().copied().unwrap_or_default(),
                channels.get(1).copied().unwrap_or_default(),
                channels.get(2).copied().unwrap_or_default(),
                channels.get(3).copied().unwrap_or_default(),
            )
            .premultiply();
            let color = pixel;
            let browser_channels = [
                browser.red(),
                browser.green(),
                browser.blue(),
                browser.alpha(),
            ];
            for (one, other) in [color.red(), color.green(), color.blue(), color.alpha()]
                .iter()
                .zip(browser_channels.iter())
            {
                let difference = one.abs_diff(*other);
                if let (Some(most), Some(count)) = (largest.get_mut(row), differing.get_mut(row)) {
                    *most = (*most).max(difference);
                    *count += usize::from(difference > 0);
                }
            }
        }
        eprintln!(
            "{values}: largest difference by row {largest:?}, values differing {differing:?}"
        );
        assert!(
            largest.iter().all(|most| *most <= MATRIX_TOLERANCE),
            "{values}: {largest:?}"
        );
    }
    Ok(())
}

/// The browser's drawings of the source through the explosions' filters,
/// each with its extra filter's text.
type ChainDrawings = Vec<(String, Vec<u8>)>;

/// The source of `color-matrix.json` and the browser's drawings of it
/// through the explosions' filters.
fn explosion_chains() -> Result<(tiny_skia::Pixmap, ChainDrawings), String> {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/screens/color-matrix.json");
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    let read: serde_json::Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let bytes = |value: &serde_json::Value| -> Vec<u8> {
        value
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_u64().and_then(|found| u8::try_from(found).ok()))
                    .collect()
            })
            .unwrap_or_default()
    };
    let source = bytes(read.get("source").ok_or("no source")?);
    let mut image = tiny_skia::Pixmap::new(256, 3).ok_or("no image")?;
    for (pixel, channels) in image.pixels_mut().iter_mut().zip(source.chunks(4)) {
        if let [red, green, blue, alpha] = channels {
            *pixel = tiny_skia::ColorU8::from_rgba(*red, *green, *blue, *alpha).premultiply();
        }
    }
    let mut chains = Vec::new();
    for chain in read
        .get("chains")
        .and_then(serde_json::Value::as_array)
        .ok_or("no chains")?
    {
        let extra = chain
            .get("extra")
            .and_then(serde_json::Value::as_str)
            .ok_or("no extra")?;
        chains.push((
            String::from(extra),
            bytes(chain.get("pixels").ok_or("no pixels")?),
        ));
    }
    Ok((image, chains))
}

/// The plasma bar, plasma and BFG explosions' filters (the transform
/// `(2,2,2)` as the SVG filter, then their saturations and hue
/// rotations) match the browser's drawing of every value of each channel
/// (`tools/oracle/color-matrix.ts`, `chains`): the opaque row to the
/// value, the translucent rows within [`MATRIX_TOLERANCE`] of their
/// premultiplied values. Ignored: it needs the browser's drawings.
#[test]
#[ignore = "needs the browser's drawings under target/"]
fn the_explosion_filters_match_the_browsers() -> Result<(), String> {
    use pb2_game::effect::EffectClass;
    let (image, chains) = explosion_chains()?;
    let mut failures = Vec::new();
    for class in [
        EffectClass::PlasmaBarExplosion,
        EffectClass::PlasmaExplosion,
        EffectClass::BfgExplosion,
    ] {
        let transform = crate::desktop::game::display::decors::effects::assembled_transform(class)
            .ok_or("no transform")?;
        let (_, chain) = transform.resolve(&[]);
        let filtered = chain.apply(&image);
        let text = transform.extra_text().ok_or("no extra filter")?;
        let (_, expected) = chains
            .iter()
            .find(|(extra, _)| extra == text)
            .ok_or("no drawing of the filter")?;
        let mut largest = [0_u8; 3];
        for (index, (pixel, channels)) in
            filtered.pixels().iter().zip(expected.chunks(4)).enumerate()
        {
            let [red, green, blue, alpha] =
                [0, 1, 2, 3].map(|at| channels.get(at).copied().unwrap_or_default());
            let browser = tiny_skia::ColorU8::from_rgba(red, green, blue, alpha).premultiply();
            let difference = [
                pixel.red().abs_diff(browser.red()),
                pixel.green().abs_diff(browser.green()),
                pixel.blue().abs_diff(browser.blue()),
                pixel.alpha().abs_diff(browser.alpha()),
            ]
            .into_iter()
            .max()
            .unwrap_or_default();
            if let Some(most) = largest.get_mut(index / 256) {
                *most = (*most).max(difference);
            }
        }
        eprintln!("{text}: largest difference by row {largest:?}");
        let [opaque, half, faint] = largest;
        if opaque > 0 || half > MATRIX_TOLERANCE || faint > MATRIX_TOLERANCE {
            failures.push(format!("{text}: {largest:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}
