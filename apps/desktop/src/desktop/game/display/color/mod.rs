//! A clip's color transform as the page draws it: a sprite sheet image
//! under a color transform is first drawn into a canvas of its size with
//! the canvas's `filter` set to the page's SVG filter, an `feColorMatrix`
//! in sRGB whose `values` are the transform's
//! `[r,0,0,0,ar, 0,g,0,0,ag, 0,0,b,0,ab, 0,0,0,a,aa].join(' ')`, and that
//! canvas is drawn instead of the image.
//!
//! The filter multiplies each channel of a pixel, its color not
//! premultiplied, in single precision: `value*(1/255)`, times the
//! multiplier, times 255, rounded half to even and clamped to 0 to 255.
//! A `values` that is not twenty numbers (a multiplier that is a text no
//! number reads, `NaN`, `undefined`, which `join` writes as nothing) makes
//! the filter the identity. Measured in the pinned Chrome with
//! `tools/oracle/color-filter.ts`: every one of the 4608 opaque values of
//! six multiplier sets agrees but three of the multiplier 0.05, whose
//! exact products end in a half (10, 90 and 170: Chrome gives 1, 5 and 9,
//! this 0, 4 and 8); the invalid sets draw the image unchanged.
//!
//! # Incomplete
//! A translucent pixel is unpremultiplied, multiplied and premultiplied
//! again here; Chrome's canvas rounds its premultiplied values on the way
//! in and out, which `tools/oracle/color-filter.ts` shows differs by up to
//! 2 for some half transparent values. The sky, the only clip drawn with a
//! transform so far, is opaque.
use num_traits::ToPrimitive;
use pb2_game::level_variables::VariableValue;
use tiny_skia::{ColorU8, Pixmap};

/// The largest channel value.
const CHANNEL_MAX: f32 = 255.0;

/// The multipliers of red, green and blue a color transform's filter
/// applies, `None` for the identity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ColorTransform {
    /// `r`, `g` and `b` as numbers, or `None` where the filter's `values`
    /// would not be twenty numbers.
    multipliers: Option<[f32; 3]>,
}

impl ColorTransform {
    /// `new ColorTransform(r,g,b)` of numbers.
    pub(crate) fn of_numbers(multipliers: [f64; 3]) -> Self {
        let values = multipliers.map(|multiplier| multiplier.is_finite().then_some(multiplier));
        Self::of_values(values)
    }

    /// `new ColorTransform(r,g,b)` of the level variables' values cases
    /// 195 to 197 give it: a number, or a text the SVG filter reads as a
    /// number; anything else makes the identity.
    pub(crate) fn of_variables(multipliers: &[VariableValue; 3]) -> Self {
        let values = multipliers.clone().map(|value| match value {
            VariableValue::Number(number) => number.is_finite().then_some(number),
            VariableValue::Text(text) => svg_number(&text),
            VariableValue::Undefined
            | VariableValue::Array(_)
            | VariableValue::Object(_)
            | VariableValue::Inherited(_) => None,
        });
        Self::of_values(values)
    }

    fn of_values(values: [Option<f64>; 3]) -> Self {
        let [Some(red), Some(green), Some(blue)] = values else {
            return Self { multipliers: None };
        };
        let multipliers = [red.to_f32(), green.to_f32(), blue.to_f32()];
        let [Some(red), Some(green), Some(blue)] = multipliers else {
            return Self { multipliers: None };
        };
        Self {
            multipliers: Some([red, green, blue]),
        }
    }

    /// `image` drawn through the filter.
    pub(crate) fn apply(&self, image: &Pixmap) -> Pixmap {
        let mut transformed = image.clone();
        let Some([red, green, blue]) = self.multipliers else {
            return transformed;
        };
        for pixel in transformed.pixels_mut() {
            let color = pixel.demultiply();
            let changed = ColorU8::from_rgba(
                channel(color.red(), red),
                channel(color.green(), green),
                channel(color.blue(), blue),
                color.alpha(),
            );
            *pixel = changed.premultiply();
        }
        transformed
    }
}

/// One channel through the filter's multiplier, in single precision.
fn channel(value: u8, multiplier: f32) -> u8 {
    let scaled = f32::from(value) * (1.0 / CHANNEL_MAX) * multiplier * CHANNEL_MAX;
    scaled
        .round_ties_even()
        .clamp(0.0, CHANNEL_MAX)
        .to_u8()
        .unwrap_or_default()
}

/// The number an SVG `values` list reads from `text`: an optional sign,
/// digits with an optional fraction (or a fraction alone) and an optional
/// exponent; `None` for any other text, `1.` and `1e` included, which the
/// pinned Chrome refuses too.
fn svg_number(text: &str) -> Option<f64> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(at) => (unsigned.get(..at)?, Some(unsigned.get(at + 1..)?)),
        None => (unsigned, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (mantissa, None),
    };
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let has_mantissa = match fraction {
        Some(fraction) => is_digits(fraction) && (whole.is_empty() || is_digits(whole)),
        None => is_digits(whole),
    };
    let has_exponent =
        exponent.is_none_or(|digits| is_digits(digits.strip_prefix(['+', '-']).unwrap_or(digits)));
    if !(has_mantissa && has_exponent) {
        return None;
    }
    text.parse::<f64>().ok().filter(|number| number.is_finite())
}

#[cfg(test)]
mod tests;
