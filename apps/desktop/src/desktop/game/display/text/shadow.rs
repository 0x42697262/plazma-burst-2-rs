//! The canvas's `drop-shadow(x y blur color)` filter on a layer, as the
//! pinned browser's Skia applies it (`SkImageFilters::DropShadow`: a blur
//! of the input, the shadow's color kept where it is opaque, moved by the
//! offset, then the input merged over it); the CSS blur value is the
//! standard deviation (`FEDropShadow` gets it as it is). The blur of the
//! raster backend is three box blurs of one window (`ThreeBoxApproxPass`,
//! the window `floor(σ·3·√(2π)/4 + 0.5)`), summed at once in 32-bit
//! integers and divided by a scaled reciprocal, for every deviation: the
//! pinned browser's Skia is built with `SK_AVOID_SLOW_RASTER_PIPELINE_BLURS`
//! (`skia/config/SkUserConfig.h`), which leaves the true Gaussian pass of
//! deviations under 2 out of the 32-bit blur, and an axis whose window is
//! 1 is not blurred (`eval_blur_passes`, the input copied where both are);
//! the color is applied by the float pipeline (`srcin` of the color over
//! the blurred pixel); a shadow moved by a fraction of a pixel is sampled
//! bilinearly by the 16-bit pipeline (`bilerp_clamp_8888`, the image
//! having a transparent border) and its color applied there; the
//! input is laid over the shadow by the legacy sprite blitter
//! (`blit_row_s32a_opaque`: the input plus the shadow times
//! `256 - alpha` over 256, saturated).
//!
//! # Incomplete
//! A deviation whose window reaches 255 (above 135.37, which
//! `FilterResult::Builder::blur` draws through a smaller copy of the
//! image, `FilterResult::rescale`) is drawn unblurred. No filter of the
//! page reaches it: every `DropShadowFilter` and `BlurFilter` it makes
//! has a constant blur of 8 or less (the labels' 3, 4 and 6, the
//! equipment's 1 and 8, the menus' 5, the blur filter's 0.55), the
//! triggers make only color matrix filters whatever the map's values, and
//! no other text of the page writes a blur
//! (`tools/oracle/filter-blurs.test.ts` reads every construction from the
//! game's scripts; `the_largest_blur_is_below_the_rescale` pins the
//! threshold here).
use num_traits::ToPrimitive;

/// A premultiplied picture: its width and height and its pixels, red,
/// green, blue and alpha, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layer {
    /// Width in pixels.
    pub(crate) width: usize,
    /// Height in pixels.
    pub(crate) height: usize,
    /// The pixels.
    pub(crate) pixels: Vec<[u8; 4]>,
}

impl Layer {
    /// A transparent layer.
    pub(crate) fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0; 4]; width * height],
        }
    }

    /// The pixel at `(column, row)`, transparent outside.
    fn at(&self, column: i64, row: i64) -> [u8; 4] {
        let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row)) else {
            return [0; 4];
        };
        if column >= self.width || row >= self.height {
            return [0; 4];
        }
        self.pixels
            .get(row * self.width + column)
            .copied()
            .unwrap_or([0; 4])
    }
}

/// Each lane of `first` with the lane of `second` through `operation`.
fn lanes(first: [u32; 4], second: [u32; 4], operation: fn(u32, u32) -> u32) -> [u32; 4] {
    let mut result = first;
    for (slot, other) in result.iter_mut().zip(second) {
        *slot = operation(*slot, other);
    }
    result
}

/// `IsEffectivelyIdentity`.
const IDENTITY_SIGMA: f32 = 0.03;

/// The window from which the blur rescales the image.
pub(crate) const MAXIMUM_WINDOW: i32 = 255;

/// `BoxBlurWindow`.
pub(crate) fn box_window(sigma: f32) -> i32 {
    let window = (sigma * 3.0 * (2.0 * core::f32::consts::PI).sqrt() / 4.0 + 0.5)
        .floor()
        .to_i32()
        .unwrap_or(1);
    window.max(1)
}

/// `SigmaToRadius`.
fn sigma_radius(sigma: f32) -> i32 {
    if sigma <= IDENTITY_SIGMA {
        return 0;
    }
    (3.0 * sigma).ceil().to_i32().unwrap_or(0)
}

/// `ThreeBoxApproxPass`: the three running sums and their circular
/// buffers over one line.
#[derive(Debug)]
struct ThreeBox {
    /// The window.
    window: usize,
    /// The distance from the first source to the first destination pixel.
    border: i64,
    /// `fDivisorFactor`.
    factor: u64,
    /// `fHalf`.
    half: u32,
    /// The three sums.
    sums: [[u32; 4]; 3],
    /// The three buffers of trailing edges, the third one longer for an
    /// even window.
    buffers: [Vec<[u32; 4]>; 3],
    /// Each buffer's cursor.
    cursors: [usize; 3],
}

impl ThreeBox {
    /// The pass for `window`.
    fn new(window: i32) -> Option<Self> {
        let size = usize::try_from(window - 1).ok()?;
        let is_odd = window & 1 == 1;
        let border = if is_odd {
            3 * ((window - 1) / 2)
        } else {
            3 * (window / 2) - 1
        };
        let squared = u32::try_from(window * window).ok()?;
        let cubed = squared * u32::try_from(window).ok()?;
        let divisor = if is_odd {
            cubed
        } else {
            cubed + squared
        };
        let factor = (1.0 / f64::from(divisor) * 4_294_967_296.0)
            .round()
            .to_u64()?;
        let last = if is_odd {
            size
        } else {
            size + 1
        };
        Some(Self {
            window: usize::try_from(window).ok()?,
            border: i64::from(border),
            factor,
            half: (divisor + 1) >> 1,
            sums: [[0; 4]; 3],
            buffers: [vec![[0; 4]; size], vec![[0; 4]; size], vec![[0; 4]; last]],
            cursors: [0; 3],
        })
    }

    /// `startBlur`.
    fn start(&mut self) {
        self.sums = [[0; 4], [0; 4], [self.half; 4]];
        for buffer in &mut self.buffers {
            buffer.fill([0; 4]);
        }
        self.cursors = [0; 3];
    }

    /// `processValue`: one step with `leading`, the blurred pixel.
    fn step(&mut self, leading: [u32; 4]) -> [u8; 4] {
        let [first, second, third] = &mut self.sums;
        *first = lanes(*first, leading, u32::wrapping_add);
        *second = lanes(*second, *first, u32::wrapping_add);
        *third = lanes(*third, *second, u32::wrapping_add);
        let factor = self.factor;
        let blurred = third.map(|sum| {
            let divided = (u64::from(sum) * factor) >> 32;
            u8::try_from(divided & 0xFF).unwrap_or_default()
        });
        let carried = [*second, *first, leading];
        for ((buffer, cursor), (sum, carry)) in self
            .buffers
            .iter_mut()
            .zip(self.cursors.iter_mut())
            .rev()
            .zip(self.sums.iter_mut().rev().zip(carried))
        {
            if let Some(trailing) = buffer.get_mut(*cursor) {
                *sum = lanes(*sum, *trailing, u32::wrapping_sub);
                *trailing = carry;
            }
            *cursor = (*cursor + 1) % buffer.len().max(1);
        }
        blurred
    }

    /// `Pass::blur` of one line: `source` reads the source pixel at an
    /// index from 0 (`None` past its end), `count` source pixels from
    /// `source_start` to `source_end` relative to the destination, which
    /// has `destination_end` pixels, written through `write`.
    fn blur(
        &mut self,
        (source_start, source_end, destination_end): (i64, i64, i64),
        source: &dyn Fn(i64) -> [u8; 4],
        write: &mut dyn FnMut(i64, [u8; 4]),
    ) {
        self.start();
        let start = source_start - self.border;
        let end = source_end - self.border;
        let mut source_index = start;
        let mut destination_index = 0;
        let mut source_cursor = 0;
        let expand = |pixel: [u8; 4]| pixel.map(u32::from);
        if destination_index < source_index {
            let common = source_index.min(destination_end);
            while destination_index < common {
                write(destination_index, [0; 4]);
                destination_index += 1;
            }
        } else if source_index < destination_index {
            let common = destination_index.min(end);
            if source_index < common {
                for _ in source_index..common {
                    let _ = self.step(expand(source(source_cursor)));
                    source_cursor += 1;
                }
                source_index = common;
            }
            if source_index < destination_index {
                for _ in source_index..destination_index {
                    let _ = self.step([0; 4]);
                }
                source_index = destination_index;
            }
        }
        let common = destination_end.min(end);
        while destination_index < common {
            let value = self.step(expand(source(source_cursor)));
            write(destination_index, value);
            source_cursor += 1;
            destination_index += 1;
        }
        let _ = source_index;
        while destination_index < destination_end {
            let value = self.step([0; 4]);
            write(destination_index, value);
            destination_index += 1;
        }
    }
}

/// `eval_blur_passes` with three box blurs of `sigma` on both axes, from
/// `input` into a layer of the same bounds: the horizontal pass into rows
/// widened by the vertical radius where its window is above 1, then the
/// vertical pass from them (or from the input) where its window is above
/// 1, the input copied where neither is; the input itself where the
/// deviation is no blur (`mapSigma`) or the window too large.
fn blur(input: &Layer, sigma: f32) -> Layer {
    if sigma <= IDENTITY_SIGMA {
        return input.clone();
    }
    let window = box_window(sigma);
    if window >= MAXIMUM_WINDOW {
        return input.clone();
    }
    let Some(mut pass) = ThreeBox::new(window) else {
        return input.clone();
    };
    let (width, height) = (input.width, input.height);
    let (Ok(width_signed), Ok(height_signed)) = (i64::try_from(width), i64::try_from(height))
    else {
        return input.clone();
    };
    let has_horizontal = pass.window > 1;
    let has_vertical = pass.window > 1;
    if !has_horizontal {
        if !has_vertical {
            return input.clone();
        }
        return vertical_pass(&mut pass, input, (0, height_signed), height);
    }
    let radius = usize::try_from(sigma_radius(sigma)).unwrap_or(0);
    let tall = height + 2 * radius;
    let mut wide = Layer::new(width, tall);
    for row in 0..height {
        let row_start = row * width;
        let read = |index: i64| {
            usize::try_from(index)
                .ok()
                .and_then(|at| input.pixels.get(row_start + at).copied())
                .unwrap_or([0; 4])
        };
        let target_row = row + radius;
        let mut write = |index: i64, value: [u8; 4]| {
            if let Some(slot) = usize::try_from(index)
                .ok()
                .and_then(|at| wide.pixels.get_mut(target_row * width + at))
            {
                *slot = value;
            }
        };
        pass.blur((0, width_signed, width_signed), &read, &mut write);
    }
    if !has_vertical {
        let mut output = Layer::new(width, height);
        for row in 0..height {
            for column in 0..width {
                if let (Some(slot), Some(value)) = (
                    output.pixels.get_mut(row * width + column),
                    wide.pixels.get((row + radius) * width + column),
                ) {
                    *slot = *value;
                }
            }
        }
        return output;
    }
    let (Ok(tall_signed), Ok(radius_signed)) = (i64::try_from(tall), i64::try_from(radius)) else {
        return input.clone();
    };
    vertical_pass(
        &mut pass,
        &wide,
        (-radius_signed, tall_signed - radius_signed),
        height,
    )
}

/// The vertical pass of `eval_blur_passes`: each column of `source`, whose
/// rows run from `source_top` to `source_bottom` relative to the output's
/// first row, blurred into the `height` rows of a new layer.
fn vertical_pass(
    pass: &mut ThreeBox,
    source: &Layer,
    (source_top, source_bottom): (i64, i64),
    height: usize,
) -> Layer {
    let width = source.width;
    let mut output = Layer::new(width, height);
    let Ok(height_signed) = i64::try_from(height) else {
        return output;
    };
    for column in 0..width {
        let read = |index: i64| {
            usize::try_from(index)
                .ok()
                .and_then(|at| source.pixels.get(at * width + column).copied())
                .unwrap_or([0; 4])
        };
        let mut write = |index: i64, value: [u8; 4]| {
            if let Some(slot) = usize::try_from(index)
                .ok()
                .and_then(|at| output.pixels.get_mut(at * width + column))
            {
                *slot = value;
            }
        };
        pass.blur(
            (source_top, source_bottom, height_signed),
            &read,
            &mut write,
        );
    }
    output
}

/// The shadow's color (premultiplied, red, green, blue and alpha from 0
/// to 1) kept where `pixel` is opaque by the float pipeline (the image
/// is drawn through a shader that keeps the pipeline in floats):
/// `color · alpha`, the alpha read as `a · (1/255)`, stored rounded.
fn source_in(color: [f32; 4], pixel: [u8; 4]) -> [u8; 4] {
    let alpha = f32::from(pixel[3]) * (1.0 / 255.0);
    color.map(|channel| to_byte(channel * alpha))
}

/// `to_unorm(v, 255)`: rounded to the nearest, ties to even.
fn to_byte(value: f32) -> u8 {
    let scaled = (value * 255.0).clamp(0.0, 255.0);
    let rounded = scaled.round_ties_even();
    rounded.to_u8().unwrap_or(u8::MAX)
}

/// `scaled_mult` (`_mm256_mulhrs_epi16`): `(a·b + 2^14) >> 15`.
fn scaled_mult(first: i16, second: i16) -> i16 {
    let product = (i32::from(first) * i32::from(second) + (1 << 14)) >> 15;
    i16::try_from(product).unwrap_or(i16::MAX)
}

/// `constrained_add`: `b` plus `a`'s bits, wrapping.
fn constrained_add(first: i16, second: u16) -> u16 {
    second.wrapping_add(u16::from_ne_bytes(first.to_ne_bytes()))
}

/// The low 16 bits of a 32-bit value as a signed lane.
fn low_lane(value: i32) -> i16 {
    let [low, high, _, _] = value.to_le_bytes();
    i16::from_le_bytes([low, high])
}

/// The 16-bit pipeline's `bilerp_clamp_8888` of `image`'s alpha at the
/// sample point `point`, transparent outside: the point quantized to
/// 16.16, the four texels lerped across in Q15, then down.
fn bilinear_alpha(image: &Layer, point: (f32, f32)) -> u16 {
    let quantize = |value: f32| {
        (65_536.0 * value + 0.5)
            .floor()
            .to_i32()
            .unwrap_or_default()
            - 32_768
    };
    let (qx, qy) = (quantize(point.0), quantize(point.1));
    let (sx, sy) = (i64::from(qx >> 16), i64::from(qy >> 16));
    let (tx, ty) = (low_lane(qx ^ 0x8000), low_lane(qy ^ 0x8000));
    let lerp_x = |left: u16, right: u16| {
        let width = low_lane((i32::from(right) - i32::from(left)) << 7);
        let middle = (right + left) << 7;
        constrained_add(scaled_mult(tx, width), middle).wrapping_add(1) >> 1
    };
    let lerp_y = |top: u16, bottom: u16| {
        let width = low_lane(i32::from(bottom) - i32::from(top));
        let middle = bottom.wrapping_add(top);
        constrained_add(scaled_mult(ty, width), middle).wrapping_add(0x80) >> 8
    };
    let alpha = |column: i64, row: i64| u16::from(image.at(column, row)[3]);
    let top = lerp_x(alpha(sx, sy), alpha(sx + 1, sy));
    let bottom = lerp_x(alpha(sx, sy + 1), alpha(sx + 1, sy + 1));
    lerp_y(top, bottom)
}

/// The shadow of `blurred` moved by `offset` with a fractional part, by
/// the 16-bit pipeline: each pixel's center moved back by the offset and
/// sampled bilinearly ([`bilinear_alpha`]), the color kept where the
/// sample is opaque (`div255(color · alpha)`), laid over nothing.
fn moved_bilinear(blurred: &Layer, offset: (f32, f32), color: [f32; 4]) -> Layer {
    let mut output = Layer::new(blurred.width, blurred.height);
    let lanes = color.map(|channel| (channel * 255.0 + 0.5).trunc().to_u32().unwrap_or(0));
    for row in 0..blurred.height {
        for column in 0..blurred.width {
            let (Some(horizontal), Some(vertical)) = (column.to_f32(), row.to_f32()) else {
                continue;
            };
            let center = (horizontal + 0.5 - offset.0, vertical + 0.5 - offset.1);
            let alpha = u32::from(bilinear_alpha(blurred, center));
            let shadow = lanes
                .map(|lane| u8::try_from(((lane * alpha + 255) >> 8).min(255)).unwrap_or(u8::MAX));
            if let Some(slot) = output.pixels.get_mut(row * blurred.width + column) {
                *slot = shadow;
            }
        }
    }
    output
}

/// `blit_row_s32a_opaque`: `top` laid over `under`.
fn sprite_over(top: [u8; 4], under: [u8; 4]) -> [u8; 4] {
    let scale = 256 - u32::from(top[3]);
    let mut blended = [0_u8; 4];
    for (slot, (source, destination)) in blended.iter_mut().zip(top.iter().zip(under)) {
        let kept = (u32::from(destination) * scale) >> 8;
        *slot = u8::try_from((u32::from(*source) + kept).min(255)).unwrap_or(u8::MAX);
    }
    blended
}

/// `drop-shadow(offset blur color)` of `input`: `color` premultiplied,
/// its channels from 0 to 1.
pub(crate) fn drop_shadow(input: &Layer, offset: (f32, f32), sigma: f32, color: [f32; 4]) -> Layer {
    let blurred = blur(input, sigma);
    let is_whole = offset.0.fract() == 0.0 && offset.1.fract() == 0.0;
    let mut merged = if is_whole {
        let mut shadow = Layer::new(input.width, input.height);
        let (Some(dx), Some(dy)) = (offset.0.to_i64(), offset.1.to_i64()) else {
            return input.clone();
        };
        for row in 0..input.height {
            for column in 0..input.width {
                let (Some(horizontal), Some(vertical)) = (column.to_i64(), row.to_i64()) else {
                    continue;
                };
                let pixel = blurred.at(horizontal - dx, vertical - dy);
                if let Some(slot) = shadow.pixels.get_mut(row * input.width + column) {
                    *slot = source_in(color, pixel);
                }
            }
        }
        shadow
    } else {
        moved_bilinear(&blurred, offset, color)
    };
    for (slot, top) in merged.pixels.iter_mut().zip(&input.pixels) {
        *slot = sprite_over(*top, *slot);
    }
    merged
}
