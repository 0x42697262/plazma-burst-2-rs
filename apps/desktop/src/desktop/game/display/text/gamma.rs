//! The pre-blend Skia gives a glyph mask before it is blended
//! (`SkMaskGamma`, `GenerateImageFromPath`'s `applyLUTToA8Mask`): the
//! pinned browser's canvas draws text with the fake gamma and the boosted
//! contrast of its surface (`SK_GAMMA_EXPONENT` 1.2, `SK_GAMMA_CONTRAST`
//! 0.2 on Linux), kept in the scaler's record as `floor(1.2 · 64) / 64`
//! and `round(0.2 · 255) / 255`; the fill color becomes a luminance of
//! three bits (each channel's top three bits widened, `CanonicalColor`,
//! then `(r·54 + g·183 + b·19) >> 8`, its top three bits widened again),
//! which picks one of eight tables of 256 alphas, each correcting the
//! blend towards the gamma of the luminance.
use num_traits::ToPrimitive;

/// `SK_GAMMA_EXPONENT` of the pinned browser's Linux build.
const GAMMA_EXPONENT: f32 = 1.2;

/// `SK_GAMMA_CONTRAST` of the pinned browser's Linux build.
const GAMMA_CONTRAST: f32 = 0.2;

/// The bits of each channel of a luminance color, `SkTMaskGamma<3, 3, 3>`.
const LUMINANCE_BITS: u32 = 3;

/// `sk_t_scale255<3>`: three bits widened to eight.
const fn scale_three_bits(base: u32) -> u32 {
    let shifted = base << (8 - LUMINANCE_BITS);
    let mut luminance = shifted;
    let mut step = LUMINANCE_BITS;
    while step < 8 {
        luminance |= shifted >> step;
        step += LUMINANCE_BITS;
    }
    luminance
}

/// `CanonicalColor` of one channel.
fn canonical(channel: u8) -> u32 {
    scale_three_bits(u32::from(channel) >> (8 - LUMINANCE_BITS))
}

/// The record's device gamma, `InternalGammaFromExternal` then back.
fn device_gamma() -> f32 {
    let internal = (GAMMA_EXPONENT * 64.0).trunc();
    internal / 64.0
}

/// The record's contrast, `InternalContrastFromExternal` then back.
fn contrast() -> f32 {
    let internal = (GAMMA_CONTRAST * 255.0 + 0.5).trunc();
    internal / 255.0
}

/// `SkGammaColorSpaceLuminance::toLuma`.
fn to_luma(gamma: f32, luminance: f32) -> f32 {
    luminance.powf(gamma)
}

/// `SkGammaColorSpaceLuminance::fromLuma`.
fn from_luma(gamma: f32, luma: f32) -> f32 {
    luma.powf(1.0 / gamma)
}

/// `apply_contrast`.
fn apply_contrast(alpha: f32, contrast: f32) -> f32 {
    alpha + ((1.0 - alpha) * contrast * alpha)
}

/// `sk_float_round2int`.
fn round_to_byte(value: f32) -> u8 {
    (value + 0.5).floor().to_u8().unwrap_or(u8::MAX)
}

/// `SkTMaskGamma_build_correcting_lut` for the luminance `source`.
fn correcting_table(source: u32, contrast: f32, gamma: f32) -> [u8; 256] {
    let mut table = [0_u8; 256];
    let source = source.to_f32().unwrap_or_default() / 255.0;
    let linear_source = to_luma(gamma, source);
    let destination = 1.0 - source;
    let linear_destination = to_luma(gamma, destination);
    let adjusted = contrast * linear_destination;
    let is_close = (source - destination).abs() < (1.0 / 256.0);
    let mut index = 0.0_f32;
    for slot in &mut table {
        let raw = index / 255.0;
        let alpha = apply_contrast(raw, adjusted);
        let entry = if is_close {
            round_to_byte(255.0 * alpha)
        } else {
            let destination_alpha = 1.0 - alpha;
            let linear_out = linear_source * alpha + destination_alpha * linear_destination;
            let out = from_luma(gamma, linear_out);
            let result = (out - destination) / (source - destination);
            round_to_byte(255.0 * result)
        };
        *slot = entry;
        index += 1.0;
    }
    table
}

/// The table the fill `color` picks: its luminance's top three bits.
pub(crate) fn table_for(color: [u8; 3]) -> [u8; 256] {
    let [red, green, blue] = color.map(canonical);
    let luminance = (red * 54 + green * 183 + blue * 19) >> 8;
    let index = luminance >> (8 - LUMINANCE_BITS);
    correcting_table(scale_three_bits(index), contrast(), device_gamma())
}
