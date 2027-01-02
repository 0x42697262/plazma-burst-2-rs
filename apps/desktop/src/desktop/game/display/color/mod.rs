//! A clip's color transform as the page draws it: a sprite sheet image
//! under a color transform is first drawn into a canvas of its size with
//! the canvas's `filter` set to the page's SVG filter, an `feColorMatrix`
//! in sRGB whose `values` are the transform's
//! `[r,0,0,0,ar, 0,g,0,0,ag, 0,0,b,0,ab, 0,0,0,a,aa].join(' ')`, and that
//! canvas is drawn instead of the image.
//!
//! A color matrix filter (trigger cases 403 and 408) goes through the
//! same SVG filter, its `values` the matrix joined by spaces.
//!
//! The filter reads each pixel's color divided by its alpha, in single
//! precision (`value/255/alpha`), applies the matrix's rows (each row's
//! four products summed in order, then its offset), clamps each to 0 to
//! 1, multiplies the color by the new alpha and stores each times 255
//! rounded half to even. A `values` that is not twenty numbers (a
//! multiplier that is a text no number reads, `NaN`, `undefined`, which
//! `join` writes as nothing) makes the filter the identity. Measured in
//! the pinned Chrome with `tools/oracle/color-filter.ts` (six multiplier
//! sets: every opaque value agrees but three ties of the multiplier 0.05)
//! and `tools/oracle/color-matrix.ts` (seven matrices over opaque and
//! translucent pixels: every premultiplied value within 1,
//! `the_color_matrices_match_the_browsers`).
//!
//! The filter's values are read when the clip is drawn, through the level
//! variables' arrays, as the page joins them then.
use num_traits::ToPrimitive;
use pb2_game::level_variables::{Inherited, ScriptArray, VariableValue, method_length};
use pb2_game::number_text::number_to_string;
use pb2_game::script_value::string_to_number;
use pb2_game::trigger::filters::{ColorFilter, FilterMatrix};
use tiny_skia::{Pixmap, PremultipliedColorU8};

/// The largest channel value.
const CHANNEL_MAX: f32 = 255.0;

/// The key the page caches a filtered image under, per source image: a
/// number, `Map` keys comparing as `SameValueZero` (every NaN alike, -0
/// as 0), or the text a number hash and an extra filter make
/// (`hash+=colorTransform.extra_filter`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CacheKey {
    /// A number's bits.
    Number(u64),
    /// A text.
    Text(String),
}

impl CacheKey {
    /// The key of the number `hash`.
    pub(crate) fn of(hash: f64) -> Self {
        if hash.is_nan() {
            return Self::Number(f64::NAN.to_bits());
        }
        Self::Number((hash + 0.0).to_bits())
    }

    /// The key of the number `hash` followed by the text `extra`.
    pub(crate) fn of_text(hash: f64, extra: &str) -> Self {
        Self::Text(format!("{}{extra}", number_to_string(hash)))
    }
}

/// A CSS color function of an extra filter, an `feColorMatrix` of
/// Blink's `FilterEffectBuilder` in sRGB (`filter_effect_builder.cc`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ColorFunction {
    /// `saturate(amount)`: `FECOLORMATRIX_TYPE_SATURATE`.
    Saturate(f32),
    /// `hue-rotate(degrees)`: `FECOLORMATRIX_TYPE_HUEROTATE`.
    HueRotate(f32),
}

/// The luminance weights of the saturation and hue rotation matrices.
const LUMINANCE: [f32; 3] = [0.213, 0.715, 0.072];

impl ColorFunction {
    /// Apply this CSS color function to `image`.
    pub(crate) fn apply(self, image: &Pixmap) -> Pixmap {
        ColorMatrix::from_rows(self.matrix()).apply(image)
    }

    /// The function's matrix (`SaturateMatrix`, `HueRotateMatrix`, in
    /// single precision; the angle through `base::DegToRad`, then `cosf`
    /// and `sinf`).
    fn matrix(self) -> [f32; MATRIX_VALUES] {
        let [red, green, blue] = LUMINANCE;
        let rows: [f32; 9] = match self {
            Self::Saturate(amount) => [
                red + 0.787 * amount,
                green - 0.715 * amount,
                blue - 0.072 * amount,
                red - 0.213 * amount,
                green + 0.285 * amount,
                blue - 0.072 * amount,
                red - 0.213 * amount,
                green - 0.715 * amount,
                blue + 0.928 * amount,
            ],
            Self::HueRotate(degrees) => {
                let radians = degrees * std::f32::consts::PI / 180.0;
                let (sine, cosine) = (radians.sin(), radians.cos());
                [
                    red + cosine * 0.787 - sine * 0.213,
                    green - cosine * 0.715 - sine * 0.715,
                    blue - cosine * 0.072 + sine * 0.928,
                    red - cosine * 0.213 + sine * 0.143,
                    green + cosine * 0.285 + sine * 0.140,
                    blue - cosine * 0.072 - sine * 0.283,
                    red - cosine * 0.213 - sine * 0.787,
                    green - cosine * 0.715 + sine * 0.715,
                    blue + cosine * 0.928 + sine * 0.072,
                ]
            }
        };
        let [m0, m1, m2, m5, m6, m7, m10, m11, m12] = rows;
        [
            m0, m1, m2, 0.0, 0.0, m5, m6, m7, 0.0, 0.0, m10, m11, m12, 0.0, 0.0, 0.0, 0.0, 0.0,
            1.0, 0.0,
        ]
    }
}

/// An extra filter of a color transform (`extra_filter`): its text, which
/// the cache key takes, and its color functions in order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ExtraFilter {
    /// The CSS text.
    pub(crate) text: &'static str,
    /// Its functions.
    pub(crate) functions: &'static [ColorFunction],
}

/// `range`, the base of the page's filter hashes.
const HASH_RANGE: f64 = 4.0;

/// The multipliers of red, green and blue of a `ColorTransform`, as its
/// fields hold them: numbers, or the level variables' values cases 195 to
/// 197 give it, read when the clip is drawn. Its alpha multiplier is 1 and
/// its offsets 0.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ColorTransform {
    /// `r`, `g` and `b`.
    multipliers: [VariableValue; 3],
    /// `extra_filter`, `None` for `''`.
    extra: Option<ExtraFilter>,
}

impl ColorTransform {
    /// `new ColorTransform(r,g,b)` of numbers.
    pub(crate) fn of_numbers(multipliers: [f64; 3]) -> Self {
        Self {
            multipliers: multipliers.map(VariableValue::Number),
            extra: None,
        }
    }

    /// `new ColorTransform(r,g,b)` of numbers, its `extra_filter` then
    /// set to `extra`.
    pub(crate) fn of_numbers_with(multipliers: [f64; 3], extra: ExtraFilter) -> Self {
        Self {
            multipliers: multipliers.map(VariableValue::Number),
            extra: Some(extra),
        }
    }

    /// The text of its extra filter, `None` without one.
    #[cfg(test)]
    pub(crate) fn extra_text(&self) -> Option<&'static str> {
        self.extra.map(|extra| extra.text)
    }

    /// `new ColorTransform(r,g,b)` of the level variables' values.
    pub(crate) fn of_variables(multipliers: &[VariableValue; 3]) -> Self {
        Self {
            multipliers: multipliers.clone(),
            extra: None,
        }
    }

    /// What the page makes of the transform at a drawing, its values read
    /// through `arrays`: `GetColorTransformedVersionOf`'s hash
    /// `r*4^7+g*4^6+b*4^5+a*4^4+ar/255*4^3+ag/255*4^2+ab/255*4+aa/255`, and
    /// the SVG filter of `toSVGFilter()`'s
    /// `[r,0,0,0,ar, 0,g,0,0,ag, 0,0,b,0,ab, 0,0,0,a,aa].join(' ')`.
    pub(crate) fn resolve(&self, arrays: &[ScriptArray]) -> (CacheKey, ColorChain) {
        let [red, green, blue] = &self.multipliers;
        let power = |times: u32| (0..times).fold(1.0, |product, _| product * HASH_RANGE);
        let times =
            |value: f64, count: u32| (0..count).fold(value, |product, _| product * HASH_RANGE);
        let hash = times(red.to_number(arrays), 7)
            + times(green.to_number(arrays), 6)
            + times(blue.to_number(arrays), 5)
            + times(1.0, 4)
            + 0.0 / CHANNEL_FULL * power(3)
            + 0.0 / CHANNEL_FULL * power(2)
            + 0.0 / CHANNEL_FULL * power(1)
            + 0.0 / CHANNEL_FULL;
        let joined = [
            joined_text(red, arrays),
            String::from("0 0 0 0 0"),
            joined_text(green, arrays),
            String::from("0 0 0 0 0"),
            joined_text(blue, arrays),
            String::from("0 0 0 0 0 1 0"),
        ]
        .join(" ");
        let matrix = ColorMatrix::of_values_text(&joined);
        match self.extra {
            None => (
                CacheKey::of(hash),
                ColorChain {
                    matrix,
                    extra: None,
                },
            ),
            Some(extra) => (
                CacheKey::of_text(hash, extra.text),
                ColorChain {
                    matrix,
                    extra: Some(extra),
                },
            ),
        }
    }

    /// `image` drawn through the filter, its values numbers or texts that
    /// need no arrays.
    pub(crate) fn apply(&self, image: &Pixmap) -> Pixmap {
        self.resolve(&[]).1.apply(image)
    }
}

/// The value as `join` writes it: `undefined` as nothing, anything else
/// as `String(value)`.
fn joined_text(value: &VariableValue, arrays: &[ScriptArray]) -> String {
    match value {
        VariableValue::Undefined => String::new(),
        VariableValue::Number(_)
        | VariableValue::Text(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => value.to_text(arrays),
    }
}

/// The 255 of the hash's offsets, `ar/255`.
const CHANNEL_FULL: f64 = 255.0;

/// What the page makes of a `ColorMatrixFilter` at a drawing, its matrix
/// read through `arrays`: `GetColorMatrixFilteredVersionOf`'s hash
/// (from -1, each `matrix[i]` times 4, 16, 64, and so on subtracted,
/// over `matrix.length` items), and the filter of `matrix.join(' ')`,
/// `None` where `join` throws (a matrix that is no array: a text, a
/// number, a plain object or a function, whose `length` the hash reads).
pub(crate) fn resolve_matrix(
    filter: &ColorFilter,
    arrays: &[ScriptArray],
) -> (CacheKey, Option<ColorMatrix>) {
    let items: Vec<f64> = match &filter.matrix {
        FilterMatrix::Numbers(numbers) => numbers.clone(),
        FilterMatrix::Value(VariableValue::Array(id)) => arrays
            .get(id.0)
            .map(|array| {
                array
                    .elements
                    .iter()
                    .map(|element| string_to_number(element))
                    .collect()
            })
            .unwrap_or_default(),
        FilterMatrix::Value(VariableValue::Text(text)) => text
            .encode_utf16()
            .map(|unit| string_to_number(&String::from_utf16_lossy(&[unit])))
            .collect(),
        FilterMatrix::Value(VariableValue::Inherited(Inherited::Method(name))) => {
            let length = method_length(name).to_usize().unwrap_or_default();
            vec![f64::NAN; length]
        }
        FilterMatrix::Value(
            VariableValue::Undefined
            | VariableValue::Number(_)
            | VariableValue::Object(_)
            | VariableValue::Inherited(Inherited::Prototype),
        ) => Vec::new(),
    };
    let mut hash = -1.0;
    let mut weight = HASH_RANGE;
    for item in &items {
        hash -= item * weight;
        weight *= HASH_RANGE;
    }
    let matrix = match &filter.matrix {
        FilterMatrix::Numbers(numbers) => Some(ColorMatrix::of_values_text(
            &numbers
                .iter()
                .map(|number| number_to_string(*number))
                .collect::<Vec<_>>()
                .join(" "),
        )),
        FilterMatrix::Value(VariableValue::Array(id)) => Some(ColorMatrix::of_values_text(
            &arrays
                .get(id.0)
                .map(|array| array.elements.join(" "))
                .unwrap_or_default(),
        )),
        FilterMatrix::Value(
            VariableValue::Undefined
            | VariableValue::Number(_)
            | VariableValue::Text(_)
            | VariableValue::Object(_)
            | VariableValue::Inherited(_),
        ) => None,
    };
    (CacheKey::of(hash), matrix)
}

/// A `ColorMatrixFilter` as the page's SVG filter applies it: its
/// `values` are the matrix joined by spaces; a list that is not twenty
/// numbers is the identity, as for a color transform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ColorMatrix {
    /// The twenty values, `None` for the identity.
    values: Option<[f32; MATRIX_VALUES]>,
}

/// The values of a color matrix.
const MATRIX_VALUES: usize = 20;

/// The values of one row of a color matrix.
const ROW_VALUES: usize = 5;

impl ColorMatrix {
    /// Construct a color matrix from 20 single-precision row-major entries.
    pub(crate) const fn from_rows(values: [f32; MATRIX_VALUES]) -> Self {
        Self {
            values: Some(values),
        }
    }

    /// The filter of the `values` text `joined`: the numbers it lists,
    /// separated by white space or commas.
    pub(crate) fn of_values_text(joined: &str) -> Self {
        let numbers: Vec<Option<f32>> = joined
            .split(|character: char| character.is_ascii_whitespace() || character == ',')
            .filter(|part| !part.is_empty())
            .map(|part| svg_number(part).and_then(|number| number.to_f32()))
            .collect();
        let mut values = [0.0_f32; MATRIX_VALUES];
        if numbers.len() != MATRIX_VALUES {
            return Self { values: None };
        }
        for (slot, number) in values.iter_mut().zip(numbers) {
            let Some(number) = number else {
                return Self { values: None };
            };
            *slot = number;
        }
        Self {
            values: Some(values),
        }
    }

    /// `image` drawn through the filter.
    pub(crate) fn apply(&self, image: &Pixmap) -> Pixmap {
        let mut filtered = image.clone();
        let Some(values) = self.values else {
            return filtered;
        };
        for pixel in filtered.pixels_mut() {
            let alpha = f32::from(pixel.alpha()) * (1.0 / CHANNEL_MAX);
            let unpremultiplied = |channel: u8| {
                if alpha <= 0.0 {
                    return 0.0;
                }
                f32::from(channel) * (1.0 / CHANNEL_MAX) / alpha
            };
            let input = [
                unpremultiplied(pixel.red()),
                unpremultiplied(pixel.green()),
                unpremultiplied(pixel.blue()),
                alpha,
            ];
            let row = |index: usize| {
                let start = index * ROW_VALUES;
                let mut sum = 0.0_f32;
                for (offset, value) in input.iter().enumerate() {
                    sum += values.get(start + offset).copied().unwrap_or_default() * value;
                }
                (sum + values
                    .get(start + ROW_VALUES - 1)
                    .copied()
                    .unwrap_or_default())
                .clamp(0.0, 1.0)
            };
            let new_alpha = row(3);
            let stored = |value: f32| {
                (value * CHANNEL_MAX)
                    .round_ties_even()
                    .clamp(0.0, CHANNEL_MAX)
                    .to_u8()
                    .unwrap_or_default()
            };
            let alpha_byte = stored(new_alpha);
            let color =
                [row(0), row(1), row(2)].map(|value| stored(value * new_alpha).min(alpha_byte));
            if let Some(changed) =
                PremultipliedColorU8::from_rgba(color[0], color[1], color[2], alpha_byte)
            {
                *pixel = changed;
            }
        }
        filtered
    }
}

/// The filter of a color transform: the SVG filter of its matrix, then
/// its extra filter's functions (`url(#svg_filter)` followed by the
/// extra filter's text).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ColorChain {
    /// The SVG filter.
    matrix: ColorMatrix,
    /// The extra filter.
    extra: Option<ExtraFilter>,
}

impl ColorChain {
    /// `image` drawn through the filter. Without an extra filter, the SVG
    /// filter alone ([`ColorMatrix::apply`]). With one, Skia joins the
    /// filters' color matrices into one color filter
    /// (`SkImageFilters::ColorFilter` composes a color filter node with
    /// its input's) whose raster pipeline runs each matrix in turn on the
    /// pixel loaded in single precision (`from_8888`, times `1/255`):
    /// `unpremul` (times `1/a`, 0 where that is not finite),
    /// `matrix_4x5` (each row `r*m0 + (g*m1 + (b*m2 + (a*m3 + m4)))`,
    /// fused), `clamp_01` and `premul`; the result stored as
    /// `round(min(max(0, v*255), 255))`, ties to even (`to_unorm`).
    pub(crate) fn apply(&self, image: &Pixmap) -> Pixmap {
        let Some(extra) = self.extra else {
            return self.matrix.apply(image);
        };
        let mut matrices: Vec<[f32; MATRIX_VALUES]> = Vec::new();
        matrices.push(self.matrix.values.unwrap_or(IDENTITY));
        matrices.extend(extra.functions.iter().map(|function| function.matrix()));
        let mut filtered = image.clone();
        for pixel in filtered.pixels_mut() {
            let mut channels = [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
                .map(|channel| f32::from(channel) * (1.0 / CHANNEL_MAX));
            for matrix in &matrices {
                channels = matrix_stage(channels, matrix);
            }
            let stored = channels.map(|value| {
                (value * CHANNEL_MAX)
                    .clamp(0.0, CHANNEL_MAX)
                    .round_ties_even()
                    .to_u8()
                    .unwrap_or_default()
            });
            let [red, green, blue, alpha] = stored;
            if let Some(changed) = PremultipliedColorU8::from_rgba(red, green, blue, alpha) {
                *pixel = changed;
            }
        }
        filtered
    }
}

/// The identity color matrix.
const IDENTITY: [f32; MATRIX_VALUES] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    0.0,
];

/// `clamp_01_`: `min(max(0, v), 1)` as `_mm_max_ps` and `_mm_min_ps` take
/// them (each the first where its comparison holds, else the second: a
/// NaN becomes 1).
fn clamp_unit(value: f32) -> f32 {
    let low = if 0.0 > value {
        0.0
    } else {
        value
    };
    if low < 1.0 {
        low
    } else {
        1.0
    }
}

/// One matrix color filter's stages on premultiplied `channels`:
/// `unpremul`, `matrix_4x5`, `clamp_01`, `premul`.
fn matrix_stage(channels: [f32; 4], matrix: &[f32; MATRIX_VALUES]) -> [f32; 4] {
    let [red, green, blue, alpha] = channels;
    let inverse = 1.0 / alpha;
    let scale = if inverse < f32::INFINITY {
        inverse
    } else {
        0.0
    };
    let input = [red * scale, green * scale, blue * scale, alpha];
    let row = |start: usize| {
        let at = |offset: usize| matrix.get(start + offset).copied().unwrap_or_default();
        let [first, second, third, fourth] = input;
        first.mul_add(
            at(0),
            second.mul_add(at(1), third.mul_add(at(2), fourth.mul_add(at(3), at(4)))),
        )
    };
    let clamped = [
        row(0),
        row(ROW_VALUES),
        row(ROW_VALUES * 2),
        row(ROW_VALUES * 3),
    ]
    .map(clamp_unit);
    let [new_red, new_green, new_blue, new_alpha] = clamped;
    [
        new_red * new_alpha,
        new_green * new_alpha,
        new_blue * new_alpha,
        new_alpha,
    ]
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
